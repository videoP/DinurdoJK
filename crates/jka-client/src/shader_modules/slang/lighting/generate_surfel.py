"""Regenerate the surfel GI compute modules (surfel_*_generated.slang) from the
current WGSL. Mirrors the source composition in renderer/lighting/surfel_gi/*.rs;
run after any change there or to the sources it borrows:

    python generate_surfel.py
"""
import math
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from wgsl_port import declaration, port, read, write  # noqa: E402

GI = "renderer/lighting/surfel_gi/"


# WGSL `alias PackedSH = array<u32, 6>`: the translator has no aliases.
PACKED_SH = ("typealias PackedSH = uint[6];\n"
             "PackedSH djk_make_PackedSH(uint a, uint b, uint c, uint d, uint e, uint f) "
             "{ PackedSH r = { a, b, c, d, e, f }; return r; }\n"
             "PackedSH djk_zero_PackedSH() { return djk_make_PackedSH(0u, 0u, 0u, 0u, 0u, 0u); }\n")


def unalias(source):
    alias = "alias PackedSH = array<u32, 6>;"
    assert alias in source and "return PackedSH(" in source
    source = (source.replace(alias, "").replace("PackedSH()", "djk_zero_PackedSH()")
              .replace("return PackedSH(", "return djk_make_PackedSH("))
    # Matrices returned by a call: columns are rows here, so M*v is mul(v, M).
    source = source.replace("transpose(tangent_basis(n))*direction", "mul(direction, transpose(tangent_basis(n)))")
    for vector in ("hemi_decode((xy+0.5)*0.5-1.0)", "vec3<f32>(cos(phi)*s,sin(phi)*s,c)"):
        source = source.replace(f"tangent_basis(n)*{vector}", f"mul({vector}, tangent_basis(n))")
    assert "tangent_basis(n)*" not in source and "tangent_basis(n))*" not in source
    return source


def core(moments):
    """mod.rs::Moments::shader_source."""
    source = read(GI + "core.wgsl") + read(GI + "packing.wgsl")
    if moments == "texture":
        capacity = int(re.search(r"const CAPACITY: u32 = ([\d_]+);", read(GI + "mod.rs"))[1].replace("_", ""))
        return source + f"const MOMENT_TILES: u32 = {math.isqrt(capacity) + 1}u;\n" + read(GI + "moments_atlas.wgsl")
    return source + read(GI + "moments_buffer.wgsl")


def material_constants():
    """material_flags.rs::shader_constants."""
    rust = read("material_flags.rs")
    words = re.findall(r"^\s*(MATERIAL_\w+) = (0x[0-9a-fA-F_]+);", rust, re.M)
    shift = re.search(r"const MATERIAL_SURFACE_KIND_SHIFT: u32 = (\d+);", rust)[1]
    return ("".join(f"const {name}: u32 = {value.replace('_', '')}u;\n" for name, value in words)
            + f"const MATERIAL_SURFACE_KIND_SHIFT: u32 = {shift}u;\n")


def live(moments):
    """live.rs::shader_source."""
    donor = read("renderer/lighting/radiance_cascades/trace.wgsl")
    out = material_constants() + core(moments).replace("@group(0)", "@group(1)") + read(GI + "live.wgsl")
    for name in ("RtAlphaVertex", "RtAlphaGeometry", "RtAlphaMaterial", "RtAlphaTexture"):
        out += "\n" + declaration(donor, f"struct {name} {{") + "\n"
    for binding in range(3, 13):
        prefix = f"@group(0) @binding({binding}) "
        out += next(line for line in donor.splitlines() if line.startswith(prefix)) + "\n"
    for name in ("closest", "v3", "v2", "texture_pixel", "sample_material", "sky_radiance"):
        out += declaration(donor, f"fn {name}(") + "\n"
    alpha = read("rt_core.wgsl")
    for name in ("rt_tc_stretch_wave", "rt_alpha_repeat_coord", "rt_rgba_texel", "rt_sample_rgba",
                 "rt_sample_alpha", "rt_alpha_generated_uv", "rt_alpha_candidate_blocks"):
        out += declaration(alpha, f"fn {name}(") + "\n"
    return out


def screen(moments):
    source = core(moments) + read(GI + "screen.wgsl")
    # The translator only keeps constants the bodies name.
    size = "@workgroup_size(COVERAGE_GROUP_SIZE, COVERAGE_GROUP_SIZE)"
    assert size in source and "const COVERAGE_GROUP_SIZE: u32 = 16u;" in source
    return source.replace(size, "@workgroup_size(16, 16)")


def material_atlas(moments):
    """atlas.rs::Atlas::new_material."""
    source = read(GI + "atlas.wgsl")
    for old, new in (
            ("texture_storage_2d_array<rgba16float,write>", "texture_storage_3d<rgba16float,write>"),
            ("vec2<i32>(i32(xy&65535u),i32(xy>>16u)),i32(page),",
             "vec3<i32>(i32(xy&65535u),i32(xy>>16u),i32(page)),"),
            ("gid.xy>=textureDimensions(atlas_out)", "gid>=textureDimensions(atlas_out)"),
            ("vec2<i32>(gid.xy),i32(gid.z),", "vec3<i32>(gid),")):
        assert source.count(old) == 1, old
        source = source.replace(old, new)
    return core(moments) + "\n" + source


def appended(name):
    return lambda moments: core(moments) + "\n" + read(GI + name)


MODULES = {
    "core": (core, ["prepare_pool", "update_pool", "count_grid", "grid_offsets", "bin_grid", "schedule_rays",
                    "prepare_trace_args", "snapshot_radiance", "integrate"]),
    "screen": (screen, ["gather_receivers", "inspect_coverage", "denoise", "resolve_irradiance",
                        "resolve_forward"]),
    "live": (live, ["trace_surfel_rays", "spawn_surfels", "spawn_atlas_surfels"]),
    "entity": (lambda moments: live(moments) + "\n" + read(GI + "entity_probes.wgsl"),
               ["entity_probe_trace", "entity_probe_clear"]),
    "atlas": (appended("atlas.wgsl"), ["atlas_reconstruct", "atlas_clear"]),
    "material": (material_atlas, ["atlas_reconstruct", "atlas_clear"]),
    "probes": (appended("probes.wgsl"), ["probe_gather"]),
}

if __name__ == "__main__":
    for name, (source, entries) in MODULES.items():
        for moments in ("texture", "buffer"):
            if sys.argv[1:] and name not in sys.argv[1:]:
                continue
            header = f"// Generated by generate_surfel.py ({name}, {moments} moments); edit the WGSL and regenerate.\n"
            try:
                text = port(unalias(source(moments)), f"surfel {name}", header, entries)
                text = text.replace('#include "full_compat.slang"\n', '#include "full_compat.slang"\n' + PACKED_SH)
                # screen.rs falls back to rgba16float where Rg11b10 cannot be stored.
                if '"r11f_g11f_b10f"' in text:
                    text = text.replace('"r11f_g11f_b10f"', "DJK_GI_FORMAT")
                    text = text.replace('#include "full_compat.slang"\n',
                                        '#ifndef DJK_GI_FORMAT\n#define DJK_GI_FORMAT "r11f_g11f_b10f"\n#endif\n'
                                        '#include "full_compat.slang"\n')
                write(HERE / f"surfel_{name}_{moments}_generated.slang", text)
            except Exception as error:  # report every module, not just the first
                print(name, moments, "FAILED", type(error).__name__, str(error)[:300])
