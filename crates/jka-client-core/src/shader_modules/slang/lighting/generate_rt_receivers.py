"""Regenerate rt_models_generated.slang and rt_local_rate_generated.slang (hardware
RT dynamic lights on models, and the local visibility compute pass). Run after any
change to their WGSL, to rt_core.wgsl, md3.wgsl, or the composing Rust:

    python generate_rt_receivers.py

Mirrors renderer/lighting/{ray_tracing,rt_models,rt_local_rate}.rs with the default
receiver features (glass on); the JKA_RT_RECEIVER_GLASS=0 diagnostic stays on WGSL.
Strings and function lists are read out of the Rust so they are not repeated here.
"""
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from wgsl_port import declaration, expand, port, read, translator, write  # noqa: E402

RAY_TRACING = read("renderer/lighting/ray_tracing.rs")
RT_MODELS = read("renderer/lighting/rt_models.rs")
RT_LOCAL_RATE = read("renderer/lighting/rt_local_rate.rs")


def literal(source, start):
    """The Rust string literal that begins at or after `start`, unescaped."""
    match = re.compile(r'"((?:\\.|[^"\\])*)"', re.S).search(source, start)
    text = re.sub(r"\\\n\s*", "", match[1])
    return text.replace("\\n", "\n").replace('\\"', '"')


def names(source, anchor):
    """The `for name in [...]` list in the Rust function that starts at `anchor`."""
    start = source.index("for name in [\n        \"rt_rand_f\"", source.index(anchor))
    return re.findall(r'"(\w+)"', source[start:source.index("]", start)])


def flags():
    values = re.findall(r"^\s*(MATERIAL_\w+) = (0x[0-9a-fA-F]+);", read("material_flags.rs"), re.M)
    return "".join(f"const {n}: u32 = {v}u;\n" for n, v in values) + "const MATERIAL_SURFACE_KIND_SHIFT: u32 = 8u;\n"


def sampled_light_loops(source):
    """Mirror of `ray_tracing.rs::rt_sampled_light_loops`."""
    loop = "for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {"
    lookup = "let light = dynamic_lights[cluster.indices[i]];"
    seeded = ("let light = rt_sample_local_emitter_seed(rt_source, input, cluster.indices[i], "
              "rt_sample_index, rt_count, rt_seed);")
    body_at = RAY_TRACING.index('let reduced = format!(r#"') + len('let reduced = format!(r#"')
    template = RAY_TRACING[body_at:RAY_TRACING.index('"#', body_at)]
    result = source
    for match in reversed(list(re.finditer(re.escape(loop), source))):
        opening = match.end() - 1
        end = translator.end_bal(source, opening, "{", "}")
        original = source[match.end():end]
        assert original.count(lookup) == 1
        sampled = original.replace(lookup, seeded)
        for normal in ("normal", "n"):
            for call in ("local_light_shadow_rgb", "rt_local_shadow_rgb"):
                sampled = sampled.replace(f"{call}(light, input.world_position, {normal})",
                                          f"rt_rate_local_shadow_rgb(light, input, {normal}, i, rt_sample_index)")
        for key, accumulators in (("result.diffuse_factor +=", ["result.diffuse_factor", "result.wet_specular"]),
                                  ("illumination +=", ["illumination"]), ("irradiance +=", ["irradiance"]),
                                  ("result +=", ["result"])):
            if key in original:
                break
        else:
            raise ValueError("RT RIS contribution accumulator changed")
        normal = "n" if "input.world_position, n)" in original else "normal"
        candidate = sampled.replace("continue;", "break;").replace(seeded, "let light = rt_light;")
        for n in ("normal", "n"):
            candidate = candidate.replace(f"rt_rate_local_shadow_rgb(light, input, {n}, i, rt_sample_index)",
                                          f"rt_ris_candidate_shadow_rgb(light, input.world_position, {n})")
        static_add = selected_add = ""
        for index, accumulator in enumerate(accumulators):
            candidate = candidate.replace(f"{accumulator} +=", f"rt_candidate_{index} +=")
            static_add += f"{accumulator} += rt_candidate_{index};\n"
            field = "contribution" if index == 0 else "specular"
            selected_add += f"{accumulator} += rt_reservoir.{field} * rt_visibility;\n"
        contribution = [f"rt_candidate_{i}" if i < len(accumulators) else "vec3<f32>(0.0)" for i in range(2)]
        reduced = template.format(LOOP=loop, candidate=candidate, static_add=static_add, selected_add=selected_add,
                                  c0=contribution[0], c1=contribution[1], normal=normal)
        result = result[:match.start()] + reduced + result[end + 1:]
    return result


def donor():
    """The parts of `ray_traced_world_shader_source` the two receivers extract from."""
    source = expand(read("bsp_lean.wgsl"))
    binding = "@group(3) @binding(7) var sky_admission_texture: texture_depth_2d_array;"
    scene = literal(RAY_TRACING, RAY_TRACING.index("concat!(\n", RAY_TRACING.index("source = source.replacen(\n        BINDING")))
    parts = RAY_TRACING[RAY_TRACING.index("concat!(\n", RAY_TRACING.index("source = source.replacen(\n        BINDING")):]
    parts = parts[:parts.index("\n        ),\n")]
    scene = "".join(literal(parts, m.start()) for m in re.finditer(r'(?m)^\s*(?=")', parts))
    assert binding in source and scene.startswith(binding)
    source = source.replace(binding, scene, 1)
    cascade = "fn cascaded_shadow_visibility(input: VertexOut, normal: vec3<f32>) -> f32 {"
    assert cascade in source
    source = source.replace(cascade, read("rt_core.wgsl") + cascade, 1)
    for signature, call in (
        ("fn local_light_shadow_visibility(light: PointLight, world_position: vec3<f32>, receiver_normal: vec3<f32>) -> f32 {",
         "ray_traced_local_shadow_visibility"),
        ("fn local_light_shadow_rgb(light: PointLight, world_position: vec3<f32>, receiver_normal: vec3<f32>) -> vec3<f32> {",
         "rt_local_shadow_rgb"),
    ):
        assert signature in source
        source = source.replace(signature, f"{signature}\n    if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) {{\n"
                                f"        return {call}(light, world_position, receiver_normal);\n    }}", 1)
    appended = literal(RAY_TRACING, RAY_TRACING.index('source.push_str("\\nfn rt_rate_local_shadow_rgb('))
    return source + appended


def scene_bindings(source):
    start = source.index("@group(3) @binding(8)")
    last = source.index("@group(3) @binding(14)")
    return source[start:source.index(";", last) + 1]


def structs(source, *wanted):
    return "".join(declaration(source, f"struct {name} ") + ";\n" for name in wanted)


def model_source():
    """Mirror of `rt_models.rs::model_shader_source`."""
    donated = donor()
    source = "\n".join((expand(read("md3.wgsl")), flags(), read("foliage_wind.wgsl"), read("shader_modules/weather/column.wgsl"), read("weather_surface.wgsl"),
                        read("model_weather.wgsl"), read("legacy_model_blend.wgsl")))
    source += "\n" + read("studio_lighting.wgsl")
    for anchor in ("@fragment\nfn fs_glass(", "@fragment fn fs_glass_mask("):
        source = source.replace(declaration(source, anchor), "", 1)
    source += structs(donated, "PointLight", "ClusterRecord", "LightingSettings")
    source += scene_bindings(donated)
    source += literal(RT_MODELS, RT_MODELS.index('"\\n@group(2) @binding(0) var<storage, read> dynamic_lights'))
    # The Rust picks the value per pipeline; the loader defines DJK_ENABLE_MAP_LIGHT_SIMULATION.
    source += "override ENABLE_MAP_LIGHT_SIMULATION: bool = false;\n"
    source += "".join(line + "\n" for line in donated.split("\n")
                      if line.startswith(("const CLUSTER_", "const LOCAL_SHADOW_NEAR:")))
    for name in names(RT_MODELS, "fn model_shader_source"):
        source += declaration(donated, f"fn {name}(") + "\n"
    source += structs(donated, "RasterGlassTriangle", "RasterGlassSlot")
    source += "@group(2) @binding(17) var<storage, read> raster_glass_slots: array<RasterGlassSlot>;\n"
    source += declaration(donated, "fn raster_glass_throughput(") + "\n"
    shaded = ("studio_light_color(model_lit_surface(input, tex, input.color.a), tex * vec4<f32>(abs(input.color.rgb), input.color.a), "
              "input.normal, input.world_position), input.normal, input.world_position, input.water_wetness)")
    for old, new, count in (
        ("@location(3) color: vec4<f32>,", "@location(3) color: vec4<f32>,\n    @location(7) raw_color: vec4<f32>,", 1),
        ("@location(3) world_position: vec3<f32>,",
         "@location(3) world_position: vec3<f32>,\n    @location(8) raw_color: vec4<f32>,", 1),
        ("output.color = input.color;", "output.color = input.color;\n    output.raw_color = input.raw_color;", 1),
        (shaded, "rt_model_color(input, tex), input.normal, input.world_position, input.water_wetness)", 2),
    ):
        assert source.count(old) == count, old
        source = source.replace(old, new)
    for name in ("rt_receiver_flags", "rt_local_rate_surface", "rt_local_rate_read", "rt_solari_ris"):
        source += read(f"{name}.wgsl")
    source += declaration(donated, "fn rt_rate_local_shadow_rgb(")
    source += sampled_light_loops(read("rt_model_lighting.wgsl"))
    return "enable wgpu_ray_query;\n" + source


def local_rate_source():
    """Mirror of `rt_local_rate.rs::shader_source`."""
    donated = donor()
    source = "enable wgpu_ray_query;\n" + flags()
    source += structs(donated, "Camera", "LightingSettings", "PointLight", "ClusterRecord")
    source += "struct VertexOut { clip_position: vec4<f32>, world_position: vec3<f32> };\n"
    source += scene_bindings(donated).replace("@group(3)", "@group(2)")
    source += "\nconst ENABLE_LOCAL_SHADOWS: bool = true;\n"
    source += "".join(line + "\n" for line in donated.split("\n") if line.startswith("const CLUSTER_"))
    for name in names(RT_LOCAL_RATE, "fn shader_source"):
        source += declaration(donated, f"fn {name}(").replace(
            "ENABLE_MAP_LIGHT_SIMULATION", "(rt_shadow_settings.flags.z != 0u)") + "\n"
    for name in ("rt_local_rate_common", "rt_local_rate_surface", "rt_local_rate_trace"):
        source += read(f"{name}.wgsl")
    return source


def main():
    write(HERE / "rt_models_generated.slang", port(
        model_source(), "RT model receivers",
        "// Hardware RT dynamic lights on models. Generated by generate_rt_receivers.py;\n"
        "// edit the WGSL and regenerate. Loaded by renderer/lighting/rt_models.rs.\n",
        entries=["vs_main", "fs_main", "fs_mask"]))
    write(HERE / "rt_local_rate_generated.slang", port(
        local_rate_source(), "RT local rate",
        "// RT local visibility compute. Generated by generate_rt_receivers.py;\n"
        "// edit the WGSL and regenerate. Loaded by renderer/lighting/rt_local_rate.rs.\n",
        entries=["main"]))


if __name__ == "__main__":
    main()
