//! Slang SPIR-V input for BSP world and sky stages (native Vulkan or validated DX12 bridge).
use super::{
    CACHE_ROOT, cache_write_lock, hex_id, module, shared_cache_path,
    validate_khronos, slang_bridge_enabled, dx12_bridge_module, logical_binding_map,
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
    sync::{Arc, Mutex, OnceLock, Weak},
};

#[path = "slang_entry_cache.rs"]
pub mod entry_cache;
#[path = "slang_reduce.rs"]
mod reduce;
#[path = "slang_fill.rs"]
mod fill;
#[path = "slang_programs.rs"]
mod programs;
#[path = "slang_spirv_store.rs"]
pub mod spirv_store;

const COMPAT: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/full_compat.slang"));
const PROFILE: &str = "spirv_1_3";
const FLAGS: &[&str] = &[
    "-emit-spirv-directly", "-fvk-use-entrypoint-name", "-fvk-use-gl-layout",
    "-matrix-layout-row-major", "-O2",
];
const VERSION: &str = "2026.8";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FragmentSource {
    Lean,
    /// Lean with the live GI receiver spliced in; `Generated` stages splice
    /// their own copy.
    LeanLiveGi,
    /// `fs_sky` / `fs_sky_outer`, box faces and cloud layers.
    Sky,
    /// The reduced program of the companion cameras, on their own layout.
    Companion,
    /// `Lean` with the material map and shader cost views (fragments only).
    Diagnostics,
    RtLean(bool),
    /// `RtLean` with the live GI receiver spliced in.
    RtLeanLiveGi(bool),
    Generated(WorldShaderVariantKey, MaterialFragmentKey),
}

impl FragmentSource {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Lean => "lean",
            Self::LeanLiveGi => "lean-live-gi",
            Self::Sky => "sky-lean",
            Self::Companion => "companion",
            Self::Diagnostics => "diagnostics",
            Self::RtLean(false) => "rt-lean-scalar",
            Self::RtLean(true) => "rt-lean-glass",
            Self::RtLeanLiveGi(false) => "rt-lean-scalar-live-gi",
            Self::RtLeanLiveGi(true) => "rt-lean-glass-live-gi",
            Self::Generated(..) => "generated",
        }
    }

    fn is_rt(self) -> bool {
        matches!(self, Self::RtLean(_) | Self::RtLeanLiveGi(_))
    }

    fn profile(self) -> &'static str {
        if self.is_rt() { "spirv_1_4" } else { PROFILE }
    }
}

struct Source {
    text: String,
    digest: [u8; 32],
    override_types: BTreeMap<&'static str, &'static str>,
    fragment_index: OnceLock<Option<entry_cache::Index>>,
    vertex_index: OnceLock<Option<entry_cache::Index>>,
}

// Apply the same output blend as materials/legacy_color.wgsl to both public
// and private snow templates. Their fog-redraw functions supply the opacity.
fn compose_legacy_fog_output(text: String) -> String {
    const MAIN: &str = "return legacy_rgb_output(apply_legacy_fog(apply_jump_shade(shaded, input.world_position), input.world_position));";
    const MINIMAL: &str = "result = apply_legacy_fog(result, input.world_ao.xyz);";
    const PROTOTYPE: &str = "float4 legacy_rgb_output(float4 color);";
    const OUTPUT: &str = r#"
float4 legacy_fog_output(float4 color, float3 world_position, float2 pixel_position, float fog_row) {
    float4 shaded = legacy_rgb_output(apply_legacy_fog(color, world_position, fog_row));
    if (surface_fog.flags.z != 1.0 || surface_fog.flags.y < 0.0) {
        return shaded;
    }
    float4 fog = legacy_separate_fog(world_position, fog_row);
    if (fog.a <= 0.0) {
        return shaded;
    }
    if (legacy_fog.values.w >= 1.5) {
        fog = legacy_fog_dither_alpha(fog, pixel_position);
    }
    float3 encoded = LEGACY_WORLD_ENCODED_BLEND ? shaded.rgb : legacy_rgb_encode(shaded.rgb);
    float3 fogged = lerp(encoded, legacy_rgb_encode(fog.rgb), fog.a);
    return float4(LEGACY_WORLD_ENCODED_BLEND ? fogged : legacy_rgb_decode(fogged), shaded.a);
}
"#;
    if (text.contains("float4 fs_main(") && !text.contains(MAIN)) || !text.contains(PROTOTYPE)
        || !text.contains("float4 legacy_separate_fog(float3 world_position)")
        || (text.contains("float4 fs_world_minimal(") && !text.contains(MINIMAL))
    {
        return text;
    }
    // Public and private templates share the same generated fog block. Replace
    // it once per template, before computing the entry cache fingerprint.
    const BOX: &str = "float2 local_fog_ray_box(float3 origin, float3 direction, float3 mins, float3 maxs)";
    const DISTANCE: &str = "float local_brush_fog_distance(float3 world_position);";
    const CLIP: &str = "    var local_normalized = radial_normalized;
    if ((has_map_fog && surface_fog.flags.x < 0.5)) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }";
    // include_str! preserves checkout line endings, while Rust string
    // literals use LF. The multiline matches below need a common form.
    let mut text = if text.contains('\r') { text.replace("\r\n", "\n") } else { text };
    let Some(start) = text.find(&format!("{BOX} {{")) else { return text; };
    let Some(end) = text[start..].find("float4 apply_legacy_fog(") else { return text; };
    text.replace_range(start..start + end, include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/legacy_local_fog.slang")));
    let mut text = text
        .replace(&format!("{BOX};"), "float local_fog_row(float3 world_position);")
        .replace(DISTANCE, "float openjk_local_fog_alpha(float forward_normalized, float row);")
        .replace("struct SurfaceFogSettings {\n    float4 color_depth;\n    float4 flags;",
            "struct SurfaceFogSettings {\n    float4 color_depth;\n    float4 flags;\n    float4 plane;")
        .replace("float shell_coverage : TEXCOORD7;", "float2 shell_fog : TEXCOORD7;")
        .replace("input.shell_coverage", "input.shell_fog.x")
        .replace("output.shell_coverage = deformation.w;", "output.shell_fog = float2(deformation.w, local_fog_row(world_position));")
        .replace("djk_out.shell_coverage = base.shell_coverage;", "djk_out.shell_fog = base.shell_fog;")
        .replace("float4 world_ao : TEXCOORD3;", "float4 world_ao : TEXCOORD3;\n    [[vk::location(5)]] float fog_row : TEXCOORD5;")
        .replace("output.world_ao = float4(world_position, input.static_ao);", "output.world_ao = float4(world_position, input.static_ao);\n    output.fog_row = local_fog_row(world_position);")
        .replace(CLIP, "")
        .replace("sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0))",
            "openjk_local_fog_alpha(forward_distance / max(authored_depth, 1.0) * authored_scale, fog_row)")
        .replace("apply_legacy_fog(float4 color, float3 world_position)", "apply_legacy_fog(float4 color, float3 world_position, float fog_row)")
        .replace("legacy_separate_fog(float3 world_position)", "legacy_separate_fog(float3 world_position, float fog_row)")
        .replace("legacy_fog_color_amount(float3 world_position)", "legacy_fog_color_amount(float3 world_position, float fog_row)")
        .replace("apply_ocean_legacy_fog(float4 color, float3 world_position)", "apply_ocean_legacy_fog(float4 color, float3 world_position, float fog_row)")
        .replace("legacy_fog_color_amount(world_position)", "legacy_fog_color_amount(world_position, fog_row)")
        .replace("legacy_separate_fog(input.world_position)", "legacy_separate_fog(input.world_position, input.shell_fog.y)")
        .replace("apply_legacy_fog(result, input.world_position)", "apply_legacy_fog(result, input.world_position, input.shell_fog.y)")
        .replace("apply_ocean_legacy_fog(ocean_color, input.world_position)", "apply_ocean_legacy_fog(ocean_color, input.world_position, input.shell_fog.y)")
        .replacen(PROTOTYPE, concat!(
            "float4 legacy_rgb_output(float4 color);\n",
            "float4 legacy_fog_output(float4 color, float3 world_position, float2 pixel_position, float fog_row);",
        ), 1)
        .replace(MAIN, "return legacy_fog_output(apply_jump_shade(shaded, input.world_position), input.world_position, input.clip_position.xy, input.shell_fog.y);")
        .replace(MINIMAL, "return legacy_fog_output(result, input.world_ao.xyz, input.clip_position.xy, input.fog_row);");
    text.push_str(OUTPUT);
    text
}

// A ClusterRecord contains 64 light indices. Returning it by value made
// Slang materialize whole arrays in fragment-local storage for dynamic
// indexing. Apply this to both public and private templates before deriving
// dependency hashes. The buffer layout, light order and RT seeds stay intact.
fn compose_cluster_reads(text: String) -> String {
    if !text.contains("ClusterRecord cluster_for_fragment(VertexOut input) {")
        || !text.contains("return light_clusters[cluster_index];")
    {
        return text;
    }
    text.replace("ClusterRecord cluster_for_fragment(VertexOut input)", "uint cluster_for_fragment(VertexOut input)")
        .replace("return light_clusters[cluster_index];", "return cluster_index;")
        .replace("cluster.count", "light_clusters[cluster].count")
        .replace("cluster.indices[i]", "light_clusters[cluster].indices[i]")
}

fn make_source(template: &'static str, indexed_lights: bool) -> Source {
    let override_types = template.lines().filter_map(|line| {
        let (declaration, initializer) = line.strip_prefix("static const ")?.split_once(" = DJK_")?;
        let (ty, name) = declaration.split_once(' ')?;
        (initializer.strip_suffix(';')? == name).then_some((name, ty))
    }).collect();
    let text = template.replace("#include \"full_compat.slang\"", COMPAT)
        // Old private generated templates still use the former scalar ambient.
        .replace("float3(djk_select(0.25 * lighting_settings.baked_indirect_adjust.x, 0.025 * lighting_settings.baked_indirect_adjust.x, rc_receiver_covered(input)))", "lighting_settings.map_ambient.rgb")
        .replace("float3(0.25 * lighting_settings.baked_indirect_adjust.x)", "lighting_settings.map_ambient.rgb");
    let text = compose_legacy_fog_output(text);
    let text = if indexed_lights { compose_cluster_reads(text) } else { text };
    Source { digest: Sha256::digest(text.as_bytes()).into(), text, override_types,
        fragment_index: OnceLock::new(), vertex_index: OnceLock::new() }
}

/// The Ninja snow compositions live in the private repository; builds without
/// it use the checked-in public template.
fn snow_template(private: jka_ninja::SnowWorldSlang, public: &'static str) -> &'static str {
    // TEMP-SNOWEXP
    if let (jka_ninja::SnowWorldSlang::Lean, Ok(path)) = (private, std::env::var("DJK_SNOW_EXP")) {
        if let Ok(text) = std::fs::read_to_string(&path) { log::warn!("[SNOWEXP] {path}"); return Box::leak(text.into_boxed_str()); }
    }
    jka_ninja::snow_world_slang(private).unwrap_or(public)
}

fn rt_source(glass: bool) -> &'static Source {
    static LEAN_SCALAR: OnceLock<Source> = OnceLock::new();
    static LEAN_GLASS: OnceLock<Source> = OnceLock::new();
    use jka_ninja::SnowWorldSlang as Snow;
    let slot = if glass { &LEAN_GLASS } else { &LEAN_SCALAR };
    slot.get_or_init(|| make_source(if glass {
        snow_template(Snow::RtLeanGlass, include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/rt_lean_glass_public.slang")))
    } else {
        snow_template(Snow::RtLeanScalar, include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/rt_lean_scalar_public.slang")))
    }, true))
}

/// Sky entries reach no Ninja code, so public and private builds share them.
/// Regenerate with `shader_modules/slang/bsp/generate_sky.py`.
fn sky_source() -> &'static Source {
    static SOURCE: OnceLock<Source> = OnceLock::new();
    SOURCE.get_or_init(|| make_source(include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/sky_lean.slang")), false))
}

fn companion_source() -> &'static Source {
    static SOURCE: OnceLock<Source> = OnceLock::new();
    SOURCE.get_or_init(|| make_source(include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/full_fast_public.slang")), false))
}

fn diagnostics_source() -> &'static Source {
    static SOURCE: OnceLock<Source> = OnceLock::new();
    SOURCE.get_or_init(|| make_source(concat!(
        include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/full_lean_public.slang")),
        include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/diagnostics.slang"))), false))
}

fn source(route: FragmentSource, indexed_lights: bool) -> Result<&'static Source, String> {
    static LIVE_GI: [OnceLock<Result<Source, String>>; 2] = [const { OnceLock::new() }; 2];
    static RT_LIVE_GI: [OnceLock<Result<Source, String>>; 2] = [const { OnceLock::new() }; 2];
    let (slot, base) = match route {
        FragmentSource::LeanLiveGi => (&LIVE_GI[usize::from(indexed_lights)], FragmentSource::Lean),
        FragmentSource::RtLeanLiveGi(glass) => (&RT_LIVE_GI[usize::from(glass)], FragmentSource::RtLean(glass)),
        _ => return Ok(template_source(route, indexed_lights)),
    };
    slot.get_or_init(|| {
        let lean = template_source(base, indexed_lights);
        let text = compose_live_gi_vertex(compose_live_gi_receiver(&lean.text)?)?;
        Ok(Source { digest: Sha256::digest(text.as_bytes()).into(), text,
            override_types: lean.override_types.clone(),
            fragment_index: OnceLock::new(), vertex_index: OnceLock::new() })
    }).as_ref().map_err(Clone::clone)
}

fn template_source(route: FragmentSource, indexed_lights: bool) -> &'static Source {
    // Keep the original source and disk identities for unlit variants and
    // vertex stages. Each template is composed only on first use.
    static LEAN: [OnceLock<Source>; 2] = [const { OnceLock::new() }; 2];
    let index = usize::from(indexed_lights);
    let slot = match route {
        FragmentSource::Lean | FragmentSource::Generated(..) => &LEAN[index],
        FragmentSource::Sky => return sky_source(),
        FragmentSource::Companion => return companion_source(),
        FragmentSource::Diagnostics => return diagnostics_source(),
        FragmentSource::RtLean(glass) => return rt_source(glass),
        FragmentSource::LeanLiveGi | FragmentSource::RtLeanLiveGi(_) => unreachable!("composed by source()"),
    };
    slot.get_or_init(|| {
        let template = snow_template(jka_ninja::SnowWorldSlang::Lean,
            include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/full_lean_public.slang")));
        make_source(template, indexed_lights)
    })
}

// Keep the private snow composition intact. Only the live recipe receives
// these static source additions; no new bindings or changed source when off.
fn compose_live_gi_receiver(template: &str) -> Result<String, String> {
    const STUB: &str = "bool rc_receiver_covered(VertexOut input) {\nreturn false;\n}";
    const SHADE: &str = "float4 shade_surface(VertexOut vertex) {";
    const RECEIVER: &str = "    if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {";
    if template.matches(STUB).count() != 1 || template.matches(SHADE).count() != 1 {
        return Err("live GI requires a compatible lean Slang template; regenerate private BSP sources".into());
    }
    // The public template already declares the settings struct.
    let receiver = include_str!("live_gi_receiver.slang");
    let receiver = match receiver.split_once("struct VoxelProbeGiSettings {") {
        Some((before, rest)) if template.contains("struct VoxelProbeGiSettings {") =>
            Cow::Owned(format!("{before}{}", rest.split_once("};").ok_or("unterminated live GI settings")?.1)),
        _ => Cow::Borrowed(receiver),
    };
    let mut source = template.replacen(STUB, &receiver, 1);
    let start = source.find(SHADE).unwrap() + SHADE.len();
    let body = braced_body(&source[start..]).ok_or("unterminated Slang surface function")?;
    // The earlier dynamic-light debug branch is not a GI receiver. Insert
    // into the final dynamic-receiver branch, after ordinary sun shadowing.
    let offset = body.rfind(RECEIVER).ok_or("live GI shading anchor missing")? + start + RECEIVER.len();
    source.insert_str(offset, concat!(
        "\n        if (ENABLE_VOXEL_GI) {\n",
        "            base = float4(base.rgb + live_gi_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);\n",
        "        }"));
    Ok(source)
}

/// `vs_generated` emits the same line itself (see `generated_vertex`).
fn compose_live_gi_vertex(mut text: String) -> Result<String, String> {
    for surface in ["0xffffffffu", "legacy_dlight_surface_id"] {
        let anchor = format!("var output = world_vertex(input, instance_index, {surface});\n");
        if text.matches(&anchor).count() != 1 {
            return Err("live GI requires compatible lean Slang vertex entries".into());
        }
        text = text.replacen(&anchor, &format!("{anchor}    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) {{ \
            output.sky_dir_ao = float4(material_gi_vertex_coord(vertex_index, instance_index), output.sky_dir_ao.w); }}\n"), 1);
    }
    Ok(text)
}

fn generated_fragment(
    template: &str, v: WorldShaderVariantKey, material: MaterialFragmentKey,
) -> Result<String, String> {
    let interface = GeneratedInterface::new(v, material);
    let mut source = if v.live_gi { compose_live_gi_receiver(template)? } else { template.to_owned() };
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
        if !v.legacy_fog {
            body = body.replace("input.fog_row", "0.0");
        }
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
/// `fs_generated` is built from.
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
        if v.legacy_fog {
            vertex.push_str("    output.fog_row = local_fog_row(input.position);\n");
        }
        if v.static_bsp_ao {
            vertex.push_str("    output.sky_dir_ao = float4(float3(0.0), input.static_ao);\n");
        }
    }
    if v.live_gi {
        vertex.push_str("    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) { output.sky_dir_ao = float4(material_gi_vertex_coord(vertex_index, instance_index), output.sky_dir_ao.w); }\n");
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
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.remap");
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
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.validate_world");
    if !route.is_rt() {
        // Multiple PSOs validate the same large relit shader while holding
        // its slot lock. Only reuse successful Vulkan 1.1 checks on identical
        // remapped words. Leave small shaders and RT on the ordinary path.
        use std::collections::VecDeque;
        static VALIDATED: Mutex<VecDeque<Box<[u32]>>> = Mutex::new(VecDeque::new());
        if !(16_384..=262_144).contains(&words.len()) {
            return validate_khronos(words);
        }
        {
            let cache = VALIDATED.lock().unwrap_or_else(|p| p.into_inner());
            if cache.iter().rev().any(|code| code.as_ref() == words) {
                let _hit = crate::slang_runtime::ShaderProfile::new("spv.validation_reuse");
                return Ok(());
            }
        }
        validate_khronos(words)?;
        let code = Box::<[u32]>::from(words);
        let mut cache = VALIDATED.lock().unwrap_or_else(|p| p.into_inner());
        // FIFO, including the >512 KiB enhanced fragments, still at most 8 MiB.
        let mut total = words.len() + cache.iter().map(|item| item.len()).sum::<usize>();
        while cache.len() >= 16 || total > 2 * 1024 * 1024 {
            total -= cache.pop_front().unwrap().len();
        }
        cache.push_back(code);
        return Ok(());
    }
    use spirv_tools::{val::Validator, TargetEnv};
    spirv_tools::val::create(Some(TargetEnv::Vulkan_1_2)).validate(words, None)
        .map_err(|error| format!("RT Khronos spirv-val (Vulkan 1.2): {error:?}"))
}

pub(super) fn prepare(
    device: &wgpu::Device, route: FragmentSource, entry: &str,
    constants: &[(&str, f64)], map: &BindingMap,
) -> Result<wgpu::ShaderModule, String> {
    prepare_stage(device, Stage::Fragment, route, entry, constants, map, None)
}

/// A vertex entry from the same templates as the fragment route.
pub(super) fn prepare_vertex(
    device: &wgpu::Device, route: FragmentSource, entry: &str,
    constants: &[(&str, f64)], map: &BindingMap,
) -> Result<wgpu::ShaderModule, String> {
    prepare_stage(device, Stage::Vertex, route, entry, constants, map, None)
}

// Keep successful modules available across the concurrently compiled passes
// of a map upload. The registry owns no devices or modules between uploads.
struct MapStages {
    device: wgpu::Device,
    retained: Mutex<Vec<Arc<PendingStage>>>,
}

static MAP_SCOPES: Mutex<Vec<Weak<MapStages>>> = Mutex::new(Vec::new());

/// A source-level Slang failure is deterministic for its compiler identity
/// (route, entry, source dependencies and defines). Remember a bounded set
/// for the process so later PSOs sharing that stage fail at once
/// instead of repeating a multi-second compile and its diagnostics.
/// Only compiler errors qualify; binding remap/validation depends on the map.
static FAILED_COMPILES: Mutex<std::collections::VecDeque<([u8; 32], String)>> =
    Mutex::new(std::collections::VecDeque::new());
const MAX_FAILED_COMPILES: usize = 64;

pub(super) fn remembered_compile_failure(digest: &[u8; 32]) -> Option<String> {
    FAILED_COMPILES.lock().unwrap_or_else(|p| p.into_inner()).iter()
        .find(|(id, _)| id == digest)
        .map(|(_, error)| format!("previous identical Slang compile failed: {error}"))
}

pub(super) fn remember_compile_failure(digest: [u8; 32], error: &str) {
    if !error.starts_with("compile Slang shader") { return; }
    let mut failed = FAILED_COMPILES.lock().unwrap_or_else(|p| p.into_inner());
    if failed.iter().any(|(id, _)| *id == digest) { return; }
    if failed.len() == MAX_FAILED_COMPILES { failed.pop_front(); }
    // The first line identifies the failure; the full text was already logged.
    failed.push_back((digest, error.lines().next().unwrap_or_default().to_owned()));
}

pub(in crate::renderer::world) fn map_stage_scope(device: &wgpu::Device) -> impl Drop {
    struct Scope(Arc<MapStages>);
    impl Drop for Scope {
        fn drop(&mut self) {
            MAP_SCOPES.lock().unwrap_or_else(|p| p.into_inner())
                .retain(|weak| weak.as_ptr() != Arc::as_ptr(&self.0));
        }
    }
    let scope = Arc::new(MapStages { device: device.clone(), retained: Mutex::new(Vec::new()) });
    MAP_SCOPES.lock().unwrap_or_else(|p| p.into_inner()).push(Arc::downgrade(&scope));
    Scope(scope)
}

// The disk slot alone cannot identify a physical module. Include compiler
// and binding identity even when sharing during a single upload.
struct PendingStage {
    device: wgpu::Device,
    key: [u8; 32],
    result: OnceLock<Result<wgpu::ShaderModule, String>>,
}

fn pending_stage(device: &wgpu::Device, slot: &[u8; 32], digest: &[u8; 32],
    map: &BindingMap, bridge: bool) -> (Arc<PendingStage>, bool)
{
    static ACTIVE: Mutex<Vec<Weak<PendingStage>>> = Mutex::new(Vec::new());
    let mut hash = Sha256::new();
    hash.update(slot);
    hash.update(digest);
    hash.update([bridge as u8]);
    for (logical, physical) in map {
        for value in [logical.group, logical.binding, physical.descriptor_set, physical.binding] {
            hash.update(value.to_le_bytes());
        }
    }
    let key = hash.finalize().into();
    let mut active = ACTIVE.lock().unwrap_or_else(|p| p.into_inner());
    active.retain(|stage| stage.strong_count() != 0);
    if let Some(stage) = active.iter().filter_map(Weak::upgrade)
        .find(|stage| stage.key == key && &stage.device == device) {
        return (stage, true);
    }
    let stage = Arc::new(PendingStage { device: device.clone(), key, result: OnceLock::new() });
    active.push(Arc::downgrade(&stage));
    (stage, false)
}

/// The ray traced templates keep two macros of the sources they are composed
/// from: an include guard, and one that picks a receiver's matrix convention.
/// The dependency index and the reducer read no conditionals, so they are given
/// the text those two leave.
fn without_conditionals(text: &str) -> Cow<'_, str> {
    const MACROS: [&str; 2] = ["DJK_WP03_ROW_REPRESENTED_WORLD_MATRICES", "DJK_WP03_GENERATED_ABI"];
    if !MACROS.iter().any(|name| text.contains(name)) { return Cow::Borrowed(text); }
    let mut defined = [false; 2];
    // Each open conditional: whether its text counts, if it is one of ours.
    let mut open: Vec<Option<bool>> = Vec::new();
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let mut words = line.trim_end().split(' ');
        let directive = words.next().filter(|word| word.starts_with('#')).unwrap_or_default();
        let ours = words.next().and_then(|name| MACROS.iter().position(|macro_name| *macro_name == name));
        let own = match (directive, ours) {
            ("#define", Some(name)) => { defined[name] = true; true }
            ("#undef", Some(name)) => { defined[name] = false; true }
            ("#ifdef", Some(name)) => { open.push(Some(defined[name])); true }
            ("#ifndef", Some(name)) => { open.push(Some(!defined[name])); true }
            ("#if" | "#ifdef" | "#ifndef", _) => { open.push(None); false }
            ("#else", _) => match open.last_mut() {
                Some(Some(counts)) => { *counts = !*counts; true }
                _ => false,
            },
            ("#endif", _) => matches!(open.pop(), Some(Some(_))),
            _ => false,
        };
        if !own && !open.contains(&Some(false)) { out.push_str(line); }
    }
    Cow::Owned(out)
}

/// Slang's output as words, ready to store.
fn stage_words(binary: &[u8], vertex: bool) -> Result<Vec<u32>, String> {
    if binary.len() < 20 || binary.len() % 4 != 0 {
        return Err("unaligned or truncated Slang SPIR-V".into());
    }
    let mut words: Vec<u32> = binary.chunks_exact(4)
        .map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect();
    if vertex {
        decorate_invariant_position(&mut words)?;
    }
    Ok(words)
}

/// What a stage's settings reduce its source to. Stages that come to the same
/// program, whatever their settings and however their source was edited, share
/// one compile of it.
struct Program {
    id: [u8; 32],
    source: String,
    /// The settings the source leaves open, for [`fill`].
    late: Vec<(u32, u32)>,
    /// Held until the stage is stored, so a second one never finds neither.
    code: programs::Code,
}

impl Program {
    fn new(route: FragmentSource, vertex: bool, entry: &str, text: &str, defines: &BTreeMap<String, String>) -> Option<Self> {
        let _profile = crate::slang_runtime::ShaderProfile::new("slang.reduce");
        let reduce::Reduced { source, late } = reduce::reduce(text, entry, defines)?;
        let identity = compiler_digest(route, vertex, entry, &Sha256::digest(source.as_bytes()).into(), &BTreeMap::new(), true);
        let id = Sha256::new().chain_update(b"djk/slang-program-v1\0").chain_update(identity).finalize().into();
        Some(Self { id, source, late, code: programs::building(&id) })
    }

    /// The stage's unmapped SPIR-V, and whether Slang had to run for it.
    fn build(&self, root: Option<&std::path::Path>, route: FragmentSource, entry: &str, stage: Stage,
        key_defines: &BTreeMap<String, String>) -> Result<(Vec<u32>, bool), String> {
        let mut held = match self.code.try_lock() {
            Ok(held) => held,
            Err(std::sync::TryLockError::Poisoned(held)) => held.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                let _wait = crate::slang_runtime::ShaderProfile::new("spv.program_wait");
                let _pause = crate::pipeline_jobs::PermitPause::begin();
                self.code.lock().unwrap_or_else(|p| p.into_inner())
            }
        };
        let mut compiled = false;
        let code = if let Some(code) = &*held { code.clone() } else {
            // A program with open settings has a slot of its own: the stage's,
            // without those settings. Like any slot it holds one version, so an
            // edit replaces the code instead of adding to it.
            let shelf = root.filter(|_| !self.late.is_empty()).map(|root| {
                let mut defines = key_defines.clone();
                for (open, _) in &self.late { defines.insert(format!("DJK_{}", reduce::LATE[*open as usize]), "open".into()); }
                (root, root.join(format!("{}.spv", hex_id(&slot_digest(route, entry, &defines, false)))))
            });
            let own = shelf.as_ref().and_then(|(root, path)| Some(read_stored(root, path, &self.id, None, false)?.0));
            let stored = own.is_some();
            let code: Arc<[u32]> = if let Some(code) = own.or_else(|| programs::find(root?, &self.id)) { code } else {
                compiled = true;
                crate::slang_runtime::compile_validated(&self.source, entry, stage, &BTreeMap::new(), FLAGS, route.profile(), VERSION, false, |binary| {
                    let words = stage_words(&binary, matches!(stage, Stage::Vertex))?;
                    validate_fragment(&words, route)?;
                    Ok(words)
                })?.0
            }.into();
            if let (false, Some((root, path))) = (stored, &shelf) {
                let bytes: Vec<u8> = code.iter().flat_map(|word| word.to_le_bytes()).collect();
                spirv_store::write(root, path, &self.id, &bytes);
                programs::record(root, &self.id, &bytes);
            }
            held.insert(code).clone()
        };
        drop(held);
        if self.late.is_empty() { return Ok((code.to_vec(), compiled)); }
        let target = if route.is_rt() { spirv_tools::TargetEnv::Vulkan_1_2 } else { spirv_tools::TargetEnv::Vulkan_1_1 };
        Ok((fill::fill(&code, &self.late, matches!(stage, Stage::Vertex), target)?, compiled))
    }
}

pub(super) fn prepare_stage(
    device: &wgpu::Device, stage: Stage, route: FragmentSource, entry: &str,
    constants: &[(&str, f64)], map: &BindingMap,
    on_pending: Option<&mut dyn FnMut()>,
) -> Result<wgpu::ShaderModule, String> {
    let bridge = slang_bridge_enabled(device);
    let logical_map;
    let map = if bridge { logical_map = logical_binding_map(map); &logical_map } else { map };
    let vertex = matches!(stage, Stage::Vertex);
    let compose = crate::slang_runtime::ShaderProfile::new("world.source_and_key");
    let indexed_lights = !vertex && constants.iter().any(|&(name, value)|
        matches!(name, "ENABLE_POINT_LIGHTS" | "ENABLE_AREA_LIGHTS") && value != 0.0);
    let source = source(route, indexed_lights)?;
    if !vertex
        && (entry == "fs_main_legacy_fog"
            || (matches!(entry, "fs_world_minimal" | "fs_generated")
                && constants.iter().any(|&(name, value)| name == "ENABLE_LEGACY_FOG" && value != 0.0)))
        && !source.text.contains("return legacy_fog_output(")
    {
        return Err("selected Slang template lacks the opaque legacy fog blend; regenerate it".into());
    }
    // Old private templates must not silently swallow the cached receiver.
    // Sky-only templates intentionally omit unreachable surface-GI helpers.
    // They receive the common world constants but do not consume cached GI.
    if !vertex && !matches!(route, FragmentSource::Sky)
        && constants.iter().any(|&(name, value)| name == "ENABLE_CACHED_WORLD_GI" && value != 0.0)
        && (!source.override_types.contains_key("ENABLE_CACHED_WORLD_GI")
            || !source.text.contains("cached_world_debug_mode")) {
        return Err("selected Slang template lacks current cached World GI receiver controls; regenerate the private template".into());
    }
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
    let full_source_digest: [u8; 32] = match &text {
        Cow::Owned(text) => Sha256::digest(text.as_bytes()).into(),
        Cow::Borrowed(_) => source.digest,
    };
    let plain = without_conditionals(&text);
    // Generated material text is variant-specific. Ordinary templates share a
    // lazily built index per stage for the lifetime of this process.
    let fingerprint = if matches!(route, FragmentSource::Generated(..)) {
        entry_cache::Index::new(&plain).and_then(|index| index.fingerprint(entry, &defines))
    } else {
        let index = if vertex { &source.vertex_index } else { &source.fragment_index };
        index.get_or_init(|| entry_cache::Index::new(&plain)).as_ref()
            .and_then(|index| index.fingerprint(entry, &defines))
    };
    if fingerprint.is_none() {
        // Correct but slow: every setting and any template edit then recompiles
        // this stage. Say so, or a new template construct can disable it unseen.
        static REPORTED: std::sync::Once = std::sync::Once::new();
        REPORTED.call_once(|| eprintln!("[SLANG CACHE] no dependency index for route={} entry={entry}: \
            keyed by the whole template (see slang_entry_cache.rs)", route.name()));
    }
    let (source_digest, key_defines, dependency_key) = match &fingerprint {
        Some(fp) => (fp.digest, &fp.defines, true),
        None => (full_source_digest, &defines, false),
    };
    let digest = compiler_digest(route, vertex, entry, &source_digest, key_defines, dependency_key);
    let linked_digest = crate::slang_runtime::module_digest(digest, &defines);
    let mut actual_digest = digest;
    let slot = slot_digest(route, entry, key_defines, false);
    let id = hex_id(&slot);
    let root = CACHE_ROOT.get().map(|root| root.join("slang"));
    let path = root.as_ref().map(|root| root.join(format!("{id}.spv")));
    // Adopt old entries without recompiling when the original full source and
    // all original defines still match. Never infer an old dependency hash.
    let legacy_digest = dependency_key.then(|| compiler_digest(route, vertex, entry,
        &full_source_digest, &defines, false));
    drop(compose);
    let (pending, shared) = pending_stage(device, &slot, &digest, map, bridge);
    if shared && pending.result.get().is_none() {
        // No stripe, registry mutex or compiler lease is held here. Only
        // fragment callers can prepare a vertex, so there is no wait cycle.
        if let Some(work) = on_pending {
            let _timer = crate::slang_runtime::ShaderProfile::new("spv.overlap_vertex");
            work();
        }
    }
    if let Some(result) = pending.result.get() {
        let _reuse = crate::slang_runtime::ShaderProfile::new("spv.stage_ready");
        return result.clone();
    }
    let mut wait = shared.then(|| (crate::slang_runtime::ShaderProfile::new("spv.stage_wait"),
        crate::pipeline_jobs::PermitPause::begin()));
    let result = pending.result.get_or_init(|| {
        drop(wait.take());
        // Only the initializer pins a module. Never retain failures or
        // grow without bound on maps with many generated materials.
        let retain = || for scope in MAP_SCOPES.lock().unwrap_or_else(|p| p.into_inner())
            .iter().filter_map(Weak::upgrade).filter(|s| &s.device == device)
        {
            let mut retained = scope.retained.lock().unwrap_or_else(|p| p.into_inner());
            if retained.len() < 128 { retained.push(pending.clone()); }
        };
        #[cfg(windows)]
        if let Some(module) = super::slang_dx12::module(device, &text, entry, stage, &defines, FLAGS,
            &digest, None, (1, 1, 1)) {
            retain();
            return Ok(module);
        }
        if bridge && route.is_rt() { return Err(super::BRIDGE_NO_RAY_QUERY.into()); }
        let (words, hit) = {
            let _lock = cache_write_lock(&slot);
            let existing = root.as_ref().zip(path.as_ref())
                .and_then(|(root, path)| read_stored(root, path, &digest, linked_digest.as_ref(), true))
                .and_then(|(mut words, linked)| {
                    remap_bindings(&mut words, map).ok()?;
                    validate_fragment(&words, route).ok()?;
                    if linked { actual_digest = linked_digest?; }
                    Some(words)
                });
            let from_program = |program: &Program| -> Result<_, String> {
                let (unmapped, compiled) = program.build(root.as_deref(), route, entry, stage, key_defines)?;
                let mut words = unmapped.clone();
                remap_bindings(&mut words, map)?;
                validate_fragment(&words, route)?;
                Ok((unmapped, words, compiled))
            };
            let program = existing.is_none().then(|| Program::new(route, vertex, entry, &plain, &defines)).flatten();
            if let Some(words) = existing {
                (words, true)
            } else if let Some((unmapped, words, linked)) = root.as_ref().and_then(|root| {
                // Only pay for the old Debug-based keys on a miss. Accept an old
                // slot only if its *compiler* identity still authenticates the code.
                let old_words = |defs, identity: &[u8; 32], debug_slot| {
                    let old = slot_digest(route, entry, defs, debug_slot);
                    let linked = crate::slang_runtime::module_digest(*identity, &defines);
                    // Never written again: converting it would pin its blob forever.
                    read_stored(root, &root.join(format!("{}.spv", hex_id(&old))), identity, linked.as_ref(), false)
                };
                let generated = matches!(route, FragmentSource::Generated(..));
                if generated {
                    if let Some(found) = old_words(key_defines, &digest, true) {
                        return Some(found);
                    }
                }
                let full_source = legacy_digest.as_ref()?;
                old_words(&defines, full_source, false)
                    .or_else(|| generated.then(|| old_words(&defines, full_source, true)).flatten())
            })
                .and_then(|(unmapped, linked)| {
                    let mut words = unmapped.clone();
                    remap_bindings(&mut words, map).ok()?;
                    validate_fragment(&words, route).ok()?;
                    Some((unmapped, words, linked))
                }) {
                if linked { actual_digest = linked_digest.unwrap_or(digest); }
                if let (Some(root), Some(path)) = (&root, &path) {
                    let bytes: Vec<u8> = unmapped.iter().flat_map(|word| word.to_le_bytes()).collect();
                    let written = spirv_store::write(root, path, &actual_digest, &bytes);
                    if !vertex && !bridge {
                        retire_replaced(written.orphaned.as_deref(), map);
                    }
                    if written.saved {
                        let record = miss_record(route, entry, &source_digest, key_defines, dependency_key);
                        let _ = std::fs::write(root.join(format!("{id}.key")), record.join("\n"));
                    }
                }
                (words, true)
            } else if let Some((unmapped, words, compiled)) = program.as_ref().and_then(|program| from_program(program)
                .inspect_err(|error| eprintln!("[SLANG REDUCE] route={} entry={entry}: compiling the full source instead: {error}", route.name()))
                .ok()) {
                let unmapped: Vec<u8> = unmapped.iter().flat_map(|word| word.to_le_bytes()).collect();
                if let (Some(root), Some(path)) = (&root, &path) {
                    let written = spirv_store::write(root, path, &digest, &unmapped);
                    if !vertex && !bridge {
                        retire_replaced(written.orphaned.as_deref(), map);
                    }
                    let record = miss_record(route, entry, &source_digest, key_defines, dependency_key);
                    if !written.saved {
                        eprintln!("[SLANG CACHE MISS] route={} entry={entry}: cache write failed", route.name());
                    } else if compiled {
                        report_miss(root, &id, &record);
                    } else {
                        rverbose!(1, "[SLANG REUSE] route={} entry={entry}: this program is already built", route.name());
                        let _ = std::fs::write(root.join(format!("{id}.key")), record.join("\n"));
                    }
                    if let Some(program) = program.as_ref().filter(|program| program.late.is_empty()) {
                        programs::record(root, &program.id, &unmapped);
                    }
                }
                (words, !compiled)
            } else {
                let prepare = |binary: Vec<u8>| -> Result<_, String> {
                    let mut words = stage_words(&binary, vertex)?;
                    let unmapped: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
                    remap_bindings(&mut words, map)?;
                    validate_fragment(&words, route)?;
                    Ok((unmapped, words))
                };
                if let Some(error) = remembered_compile_failure(&digest) {
                    return Err(error);
                }
                if program.is_none() {
                    eprintln!("[SLANG REDUCE] route={} entry={entry}: unknown source shape, compiling the full source", route.name());
                }
                let ((unmapped, words), linked) = crate::slang_runtime::compile_validated(
                    &text, entry, stage, &defines, FLAGS, route.profile(), VERSION, linked_digest.is_some(), prepare)
                    .inspect_err(|error| remember_compile_failure(digest, error))?;
                actual_digest = if linked { linked_digest.unwrap() } else { digest };
                if let (Some(root), Some(path)) = (&root, &path) {
                    let written = spirv_store::write(root, path, &actual_digest, &unmapped);
                    if !vertex && !bridge {
                        retire_replaced(written.orphaned.as_deref(), map);
                    }
                    if written.saved {
                        report_miss(root, &id, &miss_record(route, entry, &source_digest, key_defines, dependency_key));
                    } else {
                        eprintln!("[SLANG CACHE MISS] route={} entry={entry}: cache write failed", route.name());
                    }
                }
                (words, false)
            }
        };
        if crate::slang_runtime::ShaderProfile::enabled() {
            let mut hash = Sha256::new();
            for word in &words { hash.update(word.to_le_bytes()); }
            let output: [u8; 32] = hash.finalize().into();
            eprintln!("[WORLD SHADER ID] route={} entry={entry} slot={} compiler={} physical={} hit={hit} bytes={}",
                route.name(), hex_id(&slot), hex_id(&actual_digest), hex_id(&output), words.len()*4);
        }
        let module = if bridge { dx12_bridge_module(device, words, entry)? }
            else { module(device, words, entry)? };
        if crate::pipeline_jobs::pipeline_trace_enabled() {
            eprintln!("[WORLD SLANG {}] route={} entry={entry} shader_cache_hit={hit} key={} defines={}/{}",
                if vertex { "VERTEX" } else { "FRAGMENT" }, route.name(),
                if dependency_key { "entry-deps" } else { "full-source" }, key_defines.len(), defines.len());
        }
        retain();
        Ok(module)
    });
    drop(wait);
    result.clone()
}

/// [`spirv_store::read`], then the player's store for a test build (unconverted:
/// it is never written).
fn read_stored(root: &std::path::Path, path: &std::path::Path, id: &[u8; 32],
    linked: Option<&[u8; 32]>, convert: bool) -> Option<(Vec<u32>, bool)> {
    spirv_store::read(root, path, id, linked, convert).or_else(||
        spirv_store::read(&shared_cache_path(root)?, &shared_cache_path(path)?, id, linked, false))
}

/// The legacy identity is deliberately byte-for-byte compatible, so a valid
/// existing SPIR-V can be adopted into the new dependency-aware key.
fn compiler_digest(route: FragmentSource, vertex: bool, entry: &str,
    source_digest: &[u8; 32], defines: &BTreeMap<String, String>, dependency_key: bool,
) -> [u8; 32] {
    let mut identity = Sha256::new();
    identity.update(b"dinurdojk/slang-encoded-vulkan-unmapped-v3\0");
    if dependency_key { identity.update(b"entry-deps-v1\0"); }
    if vertex { identity.update(b"vertex-invariant-v1\0"); }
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
    for (name, value) in defines {
        identity.update(name.as_bytes());
        identity.update([0]);
        identity.update(value.as_bytes());
        identity.update([0]);
    }
    identity.finalize().into()
}

/// Everything that selects a shader variant, excluding anything an edit to the
/// shader or compiler setup changes.
fn slot_digest(route: FragmentSource, entry: &str, defines: &BTreeMap<String, String>, legacy: bool) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(b"dinurdojk/slang-slot-v1\0");
    for part in [route.name(), route.profile(), entry] {
        sha.update(part.as_bytes());
        sha.update([0]);
    }
    if let FragmentSource::Generated(variant, material) = route {
        if legacy {
            sha.update(format!("{variant:?}{material:?}").as_bytes());
            sha.update([0]);
        } else {
            // The two generators consume this interface and these source
            // switches. Other material values only matter via live defines.
            // The compiler digest still checks the actual generated source.
            let iface = GeneratedInterface::new(variant, material);
            sha.update(b"interface-v1\0");
            for flag in [iface.enhanced, iface.baked, iface.has_wave, iface.needs_lm,
                         iface.needs_color, iface.needs_position, variant.legacy_fog,
                         variant.static_bsp_ao, variant.live_gi] {
                sha.update([u8::from(flag)]);
            }
            for (name, ty) in iface.fields {
                sha.update(name.as_bytes());
                sha.update([0]);
                sha.update(ty.as_bytes());
                sha.update([0]);
            }
            sha.update([0]);
        }
    }
    for (name, value) in defines {
        sha.update(name.as_bytes());
        sha.update([0]);
        sha.update(value.as_bytes());
        sha.update([0]);
    }
    sha.finalize().into()
}

/// A slot moved to different code and no other converted slot uses the old
/// code, so the driver pipelines built from it are dead: drop them. An edit
/// that compiles to the same words, or old code a duplicate variant still
/// references, keeps them.
fn retire_replaced(old: Option<&[u8]>, map: &BindingMap) {
    let Some(old) = old else { return };
    if old.len() < 20 || old.len() % 4 != 0 {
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
    dependency_key: bool,
) -> Vec<String> {
    let mut lines = vec![
        format!("route={}", route.name()),
        format!("entry={entry}"),
        format!("profile={}", route.profile()),
        format!("slang={VERSION}"),
        format!("flags={}", FLAGS.join(" ")),
        format!("source={}", &hex_id(source_digest)[..16]),
        format!("key_mode={}", if dependency_key { "entry-deps" } else { "full-source" }),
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
    let previous = std::fs::read_to_string(&key).ok()
        .or_else(|| std::fs::read_to_string(shared_cache_path(&key)?).ok());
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


#[cfg(test)]
mod live_gi_tests {
    use super::*;
    use crate::renderer::world::programs::{StageProgram, WorldProgramMode};
    #[test]
    fn hybrid_live_gi_splices_only_the_enabled_template() {
        let template = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/bsp/full_lean_public.slang"));
        let off = WorldShaderVariantKey { program_mode: WorldProgramMode::Hybrid, ..Default::default() };
        let material = MaterialFragmentKey { program: StageProgram::GeneratedEnhanced, ..Default::default() };
        let before = generated_fragment(template, off, material).unwrap();
        assert!(!before.contains("float3 live_gi_indirect("));
        let live = WorldShaderVariantKey { live_gi: true, ..off };
        let after = generated_vertex(template, live, material).unwrap();
        assert_eq!(after.matches("float3 live_gi_indirect(").count(), 1);
        assert!(after.contains("material_gi_vertex_coord(vertex_index, instance_index)"));
        assert!(after.contains("base.rgb + live_gi_indirect("));
        let lean = compose_live_gi_vertex(compose_live_gi_receiver(template).unwrap()).unwrap();
        assert_eq!(lean.matches("material_gi_vertex_coord(vertex_index, instance_index)").count(), 2);
    }
}
