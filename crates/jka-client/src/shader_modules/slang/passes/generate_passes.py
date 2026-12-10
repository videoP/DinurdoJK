"""Regenerate the standalone compute and fullscreen passes (*_generated.slang) from
the current WGSL. Run after any change to one of their sources:

    python generate_passes.py
"""
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from wgsl_port import SRC, expand, port, read, write  # noqa: E402

REPO = SRC.parents[2]


def environment():
    """The `naval_sky::environment` module that the sky bakes import."""
    text = (REPO / "vendor/blue-water-sea-and-sky/sky/shaders/environment.wgsl").read_text(
        encoding="utf-8").replace("\r\n", "\n")
    return re.sub(r"^#\w+.*$", "", text, flags=re.M)


def lightmap_compose():
    """Mirror of renderer/lighting/baked_sun_shader.rs::cache_shader."""
    rust = read("renderer/lighting/baked_sun_shader.rs")
    function = rust[rust.index("fn cache_shader()"):]
    literal = function.split('r#"', 1)[1].split('"#,', 1)[0]
    world = expand(read("bsp.wgsl"))
    tone = world.index("fn baked_indirect_tone(")
    start = world.index("fn baked_file_to_linear(")
    end = world.index("fn sample_authored_baked_sun(")
    shader = literal.replace("{{", "\x00").replace("}}", "\x01")
    for part in (world[tone:start], world[start:end]):
        assert "{}" in shader
        shader = shader.replace("{}", part.replace("{", "\x02").replace("}", "\x03"), 1)
    for marker, brace in (("\x00", "{"), ("\x01", "}"), ("\x02", "{"), ("\x03", "}")):
        shader = shader.replace(marker, brace)
    shader = re.sub(r"^#import.*$", "", shader, flags=re.M)
    helpers = read("renderer/lighting/lightmap_local.wgsl").split("// Runtime receiver helpers.")[0]
    sky = re.search(r'const SKY_AND_AUX_WGSL: &str = r#"(.*?)"#;', rust, re.S)[1]
    vanilla = read("renderer/lighting/vanilla_sky_lighting.wgsl")
    shader = shader.replace("@compute @workgroup_size",
                            f"{helpers}\n{vanilla}\n{sky}\n@compute @workgroup_size")
    # WGSL infers an integer vector from these loop indices; the translator cannot.
    shader = shader.replace("vec2(x,y)", "vec2<i32>(x,y)").replace("vec2(0,i32(", "vec2<i32>(0,i32(")
    return environment() + shader


def vertex_sky():
    source = read("renderer/lighting/vertex_sky.wgsl")
    return (environment() + re.sub(r"^#import.*$", "", source, flags=re.M) + "\n"
            + read("renderer/lighting/vanilla_sky_lighting.wgsl"))


def glass_world():
    """Mirror of glass.rs::world_shader (`shader_bindings(2)`)."""
    rust = read("glass.rs")
    function = rust[rust.index("pub fn shader_bindings("):]
    literal = function.split('"', 1)[1].split('",\n', 1)[0]
    bindings = re.sub(r"\\n\\\n\s*", "\n", literal).replace("{group}", "2")
    assert bindings.endswith("\\n{}")
    return read("glass_world.wgsl") + "\n" + bindings[:-4] + "\n" + read("glass_common.wgsl")


def photo(name, constant, declaration, default):
    """A pass whose Rust substitutes a number into the WGSL: the loader defines DJK_<constant>."""
    source = read(f"renderer/{name}.wgsl")
    old = f"const {constant}: {declaration} = {constant}_VALUE;"
    assert old in source
    return source.replace(old, f"override {constant}: {declaration} = {default};")


def ao_field(samples):
    """Mirror of the depth declaration and load that renderer/ao_fields/mod.rs substitutes."""
    source = read("renderer/ao_fields/field.wgsl")
    if samples > 1:
        declare = "@group(0) @binding(1) var depth_tex: texture_depth_multisampled_2d;"
        load = "var d=0.; for(var i=0u;i<SAMPLES;i++){d=max(d,textureLoad(depth_tex,q,i32(i)));} return d;"
        declare = "override SAMPLES: u32 = 4u;\n" + declare
    else:
        declare = "@group(0) @binding(1) var depth_tex: texture_depth_2d;"
        load = "return textureLoad(depth_tex,q,0);"
    transposed = "transpose(p.local_to_world)*vec4<f32>(n,0.)"
    assert transposed in source and "// DEPTH_DECL" in source and "// DEPTH_LOAD" in source
    # Columns are rows here, so M*v is written mul(v, M) like every other product.
    source = source.replace(transposed, "mul(vec4<f32>(n,0.), transpose(p.local_to_world))")
    return source.replace("// DEPTH_DECL", declare).replace("// DEPTH_LOAD", load)


def companion_blit():
    rust = read("renderer/companion.rs")
    return rust.split('COMPANION_BLIT_WGSL: &str = r#"', 1)[1].split('"#;', 1)[0]


def complexity_composite():
    """Only the compositor of bsp_complexity.wgsl; the counting stages are world shaders."""
    source = expand(read("bsp_complexity.wgsl"))
    parts = [source[source.index("@vertex fn vs_composite"):]]
    # The translator reads `const NAME = array<..>(..)`, not the typed form.
    return re.sub(r"const (\w+): array<[^=]+= (array<)", r"const \1 = \2", parts[0])


PASSES = {
    "wireframe": lambda: expand(read("wireframe.wgsl")),
    "surface_inspector": lambda: expand(read("surface_inspector.wgsl")),
    "volume_debug": lambda: read("volume_debug.wgsl"),
    "planar_debug": lambda: expand(read("planar_debug.wgsl")),
    "companion_blit": companion_blit,
    "complexity_composite": complexity_composite,
    "collision_world": lambda: expand(read("collision_world_textured.wgsl")),
    "spectator_highlight": lambda: read("spectator_highlight.wgsl"),
    "dlss_copy": lambda: read("renderer/dlss_copy.wgsl"),
    "photo_downsample": lambda: photo("photo_downsample", "FACTOR", "i32", "2i"),
    "photo_projection": lambda: photo("photo_projection", "SAMPLES", "u32", "1u"),
    "ao_field": lambda: ao_field(1),
    "ao_field_msaa": lambda: ao_field(4),
    "hmm_fade": lambda: read("renderer/world/hmm.wgsl"),
    "glass_world": glass_world,
    "inline_transform": lambda: read("renderer/world/inline_transform.wgsl"),
    "snowflow_sim": lambda: read("snowflow_deformation_sim.wgsl"),
    "froxel_fog": lambda: expand(read("froxel_fog.wgsl")),
    "glass_edges": lambda: read("glass_edges.wgsl"),
    "glass_bounds": lambda: read("glass_bounds.wgsl"),
    "cubemap_filter": lambda: read("renderer/reflections/cubemap.wgsl"),
    "lightmap_compose": lightmap_compose,
    "vertex_sky": vertex_sky,
}

def dlss_copy_native_abi(text):
    # Explicit ABI declarations for this pass; fail rather than guessing if
    # generated source changes. The shared rendering body is not modified.
    binding = "[[vk::binding(0, 0)]] Texture2D<float4> source_texture : register(t0, space0);"
    vertex = "Varyings vs_main(uint vertex_index : SV_VulkanVertexID) {"
    if text.count(binding) != 1 or text.count(vertex) != 1:
        raise ValueError("DLSS copy ABI changed; review native DXIL declarations")
    text = text.replace(binding, """#ifdef DJK_NATIVE_DXIL
Texture2D<float4> source_texture : DJK_REG_0_0;
cbuffer DjkDrawConstants : DJK_SPECIAL_REGISTER { uint3 djk_draw_constants; };
#else
""" + binding + "\n#endif")
    text = text.replace(vertex, """#ifdef DJK_NATIVE_DXIL
Varyings vs_main(uint vertex_index : SV_VertexID) {
    vertex_index += djk_draw_constants.x;
#else
""" + vertex + "\n#endif")
    return "// DJK_NATIVE_DXIL_RECIPE dlss_copy\n" + text


if __name__ == "__main__":
    for name, source in PASSES.items():
        if sys.argv[1:] and name not in sys.argv[1:]:
            continue
        header = f"// Generated by generate_passes.py ({name}); edit the WGSL and regenerate.\n"
        try:
            text = port(source(), name, header)
            if name == "dlss_copy":
                text = dlss_copy_native_abi(text)
            write(HERE / f"{name}_generated.slang", text)
        except Exception as error:  # report every source, not just the first
            print(name, "FAILED", type(error).__name__, str(error)[:300])
