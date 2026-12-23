"""Port composed WGSL passes to checked-in Slang. Offline authoring utility, not a
runtime dependency; the generators beside the outputs call `port`.

The ports keep WGSL's matrix convention (columns stored as Slang rows, `mul(v, M)`)
like the world shaders, so they carry the `DJK_ROW_MAJOR` marker that makes the
loader (renderer/world/shader_input.rs) compile them row-major.
"""
import re
import sys
from pathlib import Path

SLANG = Path(__file__).resolve().parent
SRC = SLANG.parents[1]
sys.path.insert(0, str(SLANG / "bsp"))
import translate_bsp_source as translator  # noqa: E402


def read(path):
    """A file under crates/jka-client-core/src with LF newlines."""
    return (SRC / path).read_text(encoding="utf-8").replace("\r\n", "\n")


def expand(source):
    """Mirror of shader_source_codegen.rs (no nested includes)."""
    def include(match):
        path, section = match[1].split("#")
        body = read("shader_modules/" + path)
        return body.split(f"// @djk-section {section}\n", 1)[1].split("// @djk-endsection", 1)[0]
    return re.sub(r"^[ \t]*// @djk-include (\S+)[ \t]*$", include, source, flags=re.M)


def declaration(source, anchor):
    start = source.index(anchor)
    end = translator.end_bal(source, source.index("{", start), "{", "}")
    return source[start:end + 1]


def _pointer_parameters(source):
    """Turn `ptr<function,T>` parameters into plain ones; returns the inout list."""
    inout = {}
    for head in list(re.finditer(r"\bfn (\w+)\(", source)):
        end = translator.end_bal(source, head.end() - 1)
        names = re.findall(r"(\w+)\s*:\s*ptr<function\b", source[head.end():end])
        if names:
            inout[head[1]] = names
    for function, names in inout.items():
        head = re.search(rf"\bfn {function}\(", source)
        start = source.index("{", head.end())
        end = translator.end_bal(source, start, "{", "}")
        body = source[start:end]
        for name in names:
            body = body.replace(f"(*{name}).", f"{name}.")
            body = re.sub(rf"(?<![\w)\]])(?<![\w)\]] )\*{name}\b", name, body)
        source = source[:start] + body + source[end:]
        position = 0
        calls = re.compile(rf"(?<!fn )\b{function}\(")
        while (call := calls.search(source, position)):
            close = translator.end_bal(source, call.end() - 1)
            arguments = re.sub(r"&(?=[A-Za-z_])", "", source[call.end():close])
            source = source[:call.end()] + arguments + source[close:]
            position = call.end()
    source = re.sub(r"ptr<function\s*,\s*([^,)]+(?:<[^>]*>)?)>", r"\1", source)
    return source, inout


def _array_arguments(source):
    """`return f(x, array<T, N>(...));` needs the array in a local first."""
    pattern = re.compile(r"return (\w+)\((\w+), (?=array<)")
    while (match := pattern.search(source)):
        end = translator.end_bal(source, source.index("(", match.start()))
        array = source[match.end():end]
        source = (source[:match.start()] + f"let djk_ramp = {array};\n"
                  + f"return {match[1]}({match[2]}, djk_ramp)" + source[end + 1:])
    return source


def _array_returns(source):
    """`return array<T, N>(...);` needs the array in a local first."""
    pattern = re.compile(r"return\s+(?=array<)")
    while (match := pattern.search(source)):
        close = translator.end_bal(source, source.index("<", match.end()), "<", ">")
        end = translator.end_bal(source, source.index("(", close))
        array = source[match.end():end + 1]
        source = (source[:match.start()] + f"let djk_return = {array};\n    return djk_return"
                  + source[end + 1:])
    return source


def _runtime_array_wrappers(source):
    """`struct W { items: array<T> }` bound as storage is the array itself."""
    pattern = r"\bstruct\s+(\w+)\s*\{\s*(\w+)\s*:\s*(array<[\w<> ]+>)\s*,?\s*\}\s*;?"
    for struct, member, array in re.findall(pattern, translator.clean(source)):
        if "," in array:
            continue
        bound = re.findall(rf"var<storage[^>]*>\s*(\w+)\s*:\s*{struct}\s*;", source)
        for name in bound:
            source = re.sub(rf"(var<storage[^>]*>\s*{name}\s*:\s*){struct}\s*;",
                            lambda m: m[1] + array + ";", source)
            source = re.sub(rf"\b{name}\.{member}\b", name, source)
        if bound:
            source = re.sub(rf"\bstruct\s+{struct}\s*\{{[^}}]*\}}\s*;?", "", source)
    return source


def _single_struct_storage(source):
    """A single-struct read-only or read-write buffer is a one-element array."""
    pattern = r"var<storage,\s*(?:read|read_write)>\s*(\w+)\s*:\s*([A-Z]\w*)\s*;"
    for name, struct in re.findall(pattern, source):
        source = re.sub(rf"(var<storage,\s*\w+>\s*{name}\s*:\s*){struct}\b",
                        lambda m: m[1] + f"array<{struct}>", source)
        source = re.sub(rf"\b{name}\.", f"{name}[0].", source)
    # A single vector or scalar too (Blue Water's sky_mean: `var<storage, read_write> m: vec4<f32>`).
    pattern = r"var<storage,\s*(?:read|read_write)>\s*(\w+)\s*:\s*((?:vec[234]<\w+>|[fiu]32))\s*;"
    for name, value in re.findall(pattern, source):
        source = re.sub(rf"(var<storage,\s*\w+>\s*{name}\s*:\s*){re.escape(value)}\s*;",
                        lambda m: m[1] + f"array<{value}>;", source)
        source = re.sub(rf"(?<![\w.]){name}\b(?!\s*(?:\[|:))", f"{name}[0]", source)
    return source


# WGSL builtins the BSP route never needed, added to a port only when it uses them.
def _stores():
    text = ""
    for kind, coord in (("RWTexture2D", "int2"), ("RWTexture3D", "int3")):
        for element, value, swizzle in (("float4", "float4", ""), ("float", "float4", ".x"),
                                        ("float2", "float4", ".xy"), ("uint", "uint4", ".x"),
                                        ("uint4", "uint4", "")):
            text += f"void textureStore({kind}<{element}> tex, {coord} p, {value} v) {{ tex[p] = v{swizzle}; }}\n"
    for element, value, swizzle in (("float4", "float4", ""), ("float", "float4", ".x"), ("uint", "uint4", ".x"),
                                    ("uint4", "uint4", "")):
        text += (f"void textureStore(RWTexture2DArray<{element}> tex, int2 p, int layer, {value} v) "
                 f"{{ tex[int3(p, layer)] = v{swizzle}; }}\n")
    return text


# WGSL's RayIntersection; `object_to_world` keeps columns as rows like every matrix here.
RAY_INTERSECTION = ("struct RayIntersection { uint kind; uint instance_custom_data; uint geometry_index; "
                    "uint primitive_index; float2 barycentrics; float4x3 object_to_world; float t; };\n")


HELPERS = {
    # GLSL.std.450 PackHalf2x16: no 16-bit capability, unlike f32tof16.
    "djk_pack2x16float": "uint djk_pack2x16float(float2 v) { return packHalf2x16(v); }\n",
    "djk_unpack2x16float": "float2 djk_unpack2x16float(uint v) { return unpackHalf2x16ToFloat(v); }\n",
    "pack4x8unorm": "uint pack4x8unorm(float4 v) { uint4 q = uint4(floor(saturate(v) * 255.0 + 0.5)); "
                    "return q.x | (q.y << 8u) | (q.z << 16u) | (q.w << 24u); }\n",
    "unpack4x8unorm": "float4 unpack4x8unorm(uint v) "
                      "{ return float4(uint4(v, v >> 8u, v >> 16u, v >> 24u) & 255u) / 255.0; }\n",
    "pack4x8snorm": "uint pack4x8snorm(float4 v) { uint4 q = uint4(int4(floor(clamp(v, -1.0, 1.0) * 127.0 + 0.5))) & 255u; "
                    "return q.x | (q.y << 8u) | (q.z << 16u) | (q.w << 24u); }\n",
    "unpack4x8snorm": "float4 unpack4x8snorm(uint v) "
                      "{ int4 q = int4(uint4(v << 24u, v << 16u, v << 8u, v)) >> 24; "
                      "return clamp(float4(q) / 127.0, -1.0, 1.0); }\n",
    "pack2x16snorm": "uint pack2x16snorm(float2 v) { int2 q = int2(floor(0.5 + 32767.0 * clamp(v, -1.0, 1.0))); "
                     "return (uint(q.x) & 0xffffu) | (uint(q.y) << 16u); }\n",
    "unpack2x16snorm": "float2 unpack2x16snorm(uint v) { return unpackSnorm2x16ToFloat(v); }\n",
    "textureStore": _stores(),
}


def _integer_textures(text):
    """textureLoad/textureDimensions for the unsigned textures a port declares."""
    added = ""
    if "Texture2D<uint4>" in text:
        added += ("uint4 textureLoad(Texture2D<uint4> tex, int2 p, int mip) { return tex.Load(int3(p, mip)); }\n"
                  "uint2 textureDimensions(Texture2D<uint4> tex) "
                  "{ uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }\n")
    if "Texture2DArray<uint4>" in text:
        added += ("uint4 textureLoad(Texture2DArray<uint4> tex, int2 p, int layer, int mip) "
                  "{ return tex.Load(int4(p, layer, mip)); }\n"
                  "uint2 textureDimensions(Texture2DArray<uint4> tex) "
                  "{ uint w, h, n; tex.GetDimensions(w, h, n); return uint2(w, h); }\n")
    return added


def _storage_dimensions(text):
    """textureDimensions for the storage textures a port declares."""
    added = ""
    for kind, element in sorted(set(re.findall(r"\b(RWTexture2D|RWTexture3D|RWTexture2DArray)<(\w+)> \w+ :", text))):
        n = 3 if kind == "RWTexture3D" else 2
        names = "w, h, d" if kind != "RWTexture2D" else "w, h"
        added += (f"uint{n} textureDimensions({kind}<{element}> tex) {{ uint {names}; tex.GetDimensions({names}); "
                  f"return uint{n}({'w, h, d' if n == 3 else 'w, h'}); }}\n")
    return added


def _shorthand_types(source):
    """`vec3f`, `vec2u`, `mat4x4f` to the spelled-out forms the translator reads."""
    element = {"f": "f32", "u": "u32", "i": "i32"}
    source = re.sub(r"\b(vec[234])([fui])\b", lambda m: f"{m[1]}<{element[m[2]]}>", source)
    return re.sub(r"\b(mat[234]x[234])f\b", r"\1<f32>", source)


def _uniform_arrays(source):
    """A bare uniform array becomes the single member of a block."""
    pattern = r"var<uniform>\s*(\w+)\s*:\s*(array<(?:[^<>;]|<[^<>]*>)*>)\s*;"
    for name, array in re.findall(pattern, source):
        binding = re.search(rf"(@group\(\d+\)\s*@binding\(\d+\)\s*)var<uniform>\s*{name}\b[^;]*;", source)
        source = source.replace(binding[0], f"struct DjkBlock_{name} {{ items: {array} }};\n"
                                f"{binding[1]}var<uniform> {name}: DjkBlock_{name};")
        source = re.sub(rf"(?<![.\w]){name}\[", f"{name}.items[", source)
    return source


def _float_atomics(source):
    return re.findall(r"(\w+)\s*:\s*array<\s*atomic<f32>\s*>", source)


def _workgroup_count(source):
    """`@builtin(num_workgroups)` has no semantic; it becomes a local."""
    pattern = r"@builtin\(num_workgroups\)\s*(\w+)\s*:\s*vec3<u32>\s*,?"
    while (match := re.search(pattern, source)):
        source = source[:match.start()] + source[match.end():]
        body = source.index("{", match.start()) + 1
        source = source[:body] + f"\n    let {match[1]} = WorkgroupCount();" + source[body:]
    return re.sub(r",(\s*)\)", r"\1)", source)


def _atomics(source):
    """Atomics are plain words; the read-modify-write calls become Interlocked*."""
    if "atomic" not in source:
        return source
    # Float atomics are Slang's Atomic<float> and keep method calls; `port`
    # restores the element type on their declarations.
    floats = _float_atomics(source)
    source = re.sub(r"\batomic<(u32|i32|u64|f32)>", r"\1", source)
    for call, method in (("atomicAdd", "add"), ("atomicLoad", "load"), ("atomicStore", "store")):
        for name in floats:
            while (match := re.search(rf"\b{call}\(\s*&\s*{name}\[", source)):
                open_at = source.index("(", match.start())
                close = translator.end_bal(source, open_at)
                target, *values = translator.split(source[open_at + 1:close], False)
                source = (source[:match.start()] + f"{target.strip().lstrip('&')}.{method}({', '.join(values)})"
                          + source[close + 1:])
    # `let r = atomicCompareExchangeWeak(..)`: the strong 64-bit form never
    # fails spuriously, so `exchanged` is the comparison.
    pattern = r"\blet\s+(\w+)\s*=\s*atomicCompareExchangeWeak\(\s*&\s*([^;]+?),\s*(\w+)\s*,\s*(\w+)\s*\)\s*;"
    for result, target, expected, value in re.findall(pattern, source):
        source = re.sub(pattern, lambda m: f"var {result}_old: u64; InterlockedCompareExchange("
                        f"{target}, {expected}, {value}, {result}_old);", source, count=1)
        source = source.replace(f"{result}.exchanged", f"{result}_old == {expected}")
        source = source.replace(f"{result}.old_value", f"{result}_old")
    source = translator.rewrite_calls(source, "atomicStore", lambda a: f"{a[0].lstrip('&')} = {a[1]}")
    source = translator.rewrite_calls(source, "atomicLoad", lambda a: a[0].lstrip("&"))
    # workgroupUniformLoad is a barrier followed by the load.
    source = re.sub(r"^([ \t]*)(.*?)workgroupUniformLoad\(\s*&\s*(\w+)\s*\)",
                    r"\1workgroupBarrier();" + "\n" + r"\1\2\3", source, flags=re.M)
    for op in ("Max", "Min", "Add", "Or", "And", "Xor"):
        # The previous-value forms: `let x = atomicOp(..);` and `x = atomicOp(..);`.
        call = rf"atomic{op}\(\s*&\s*([^;]+?)\s*\)\s*;"
        source = re.sub(rf"\blet\s+(\w+)\s*=\s*{call}",
                        lambda m: f"var {m[1]}: u32; Interlocked{op}({m[2]}, {m[1]});", source)
        source = re.sub(rf"(?<![\w.\]])([A-Za-z_][\w.\[\]]*)\s*=\s*{call}",
                        lambda m: f"{{ var djk_original: u32; Interlocked{op}({m[2]}, djk_original); "
                                  f"{m[1]} = djk_original; }}", source)
        assert not re.search(rf"[=(,+\-*/]\s*atomic{op}\(", source), f"atomic{op} used as a value"
        source = re.sub(rf"\batomic{op}\(\s*&", f"Interlocked{op}(", source)
    return source


def _matrix_pattern(source):
    clean = translator.clean(source)
    fields = set()
    for body in re.findall(r"\bstruct\s+\w+\s*\{([^}]*)\}", clean):
        fields |= set(re.findall(r"(\w+)\s*:\s*(?:array<\s*)?mat\dx\d", body))
    names = set(re.findall(r"\b(?:let|var|const)\s+(\w+)\s*(?::\s*mat\dx\d[^=;]*)?=\s*mat\dx\d", clean))
    names |= set(re.findall(r"[(,]\s*(\w+)\s*:\s*mat\dx\d", clean))
    if "RayIntersection" in clean:
        fields.add("object_to_world")
    index = r"(?:\[[^\]\n]*\])"
    choices = []
    if fields:
        choices.append(rf"\b\w+{index}?(?:\.\w+{index}?)*?\.(?:{'|'.join(sorted(fields))}){index}?")
    if names:
        choices.append(rf"(?<![.\w])(?:{'|'.join(sorted(names))})")
    if not choices:
        return r"(?!x)x"
    return r"(?:" + "|".join(choices) + r")(?![\w.\[])"


def port(source, label, header, entries=None, parts=False):
    """Translate composed WGSL. `entries` defaults to every entry point."""
    source = _uniform_arrays(_shorthand_types(translator.clean(source)))
    floats = _float_atomics(source)
    source = _atomics(source)
    # `vec2(1)` is an integer vector in WGSL; the translator assumes float.
    integer = r"(?:-?\d+u?|i32\([^()]*\))"
    source = re.sub(rf"\bvec([234])\(\s*({integer}(?:\s*,\s*{integer})*)\s*\)", r"vec\1<i32>(\2)", source)
    # WGSL's phony assignment is a plain call statement.
    source = re.sub(r"(?m)^([ \t]*)_\s*=\s*(?=\w+\()", r"\1", source)
    source, inout = _pointer_parameters(_workgroup_count(source))
    source = _single_struct_storage(_runtime_array_wrappers(_array_arguments(_array_returns(source))))
    if entries is None:
        entries = []
        for stage in ("compute", "fragment", "vertex"):
            entries += re.findall(rf"@{stage}\b(?:\s*@\w+(?:\([^)]*\))?)*\s*fn\s+(\w+)", source)
    translator.MATRIX_LHS = _matrix_pattern(source)
    ray_query = "ray_query" in source or "acceleration_structure" in source
    source = re.sub(r"\benable\s+\w+\s*;", "", source)
    text, _ = translator.translate(source, entries, label)
    for function, names in inout.items():
        signature = re.search(rf"^\w+ {function}\((.*?)\)", text, re.M)
        if not signature:
            continue
        parameters = signature[1]
        for name in names:
            parameters, count = re.subn(rf"(^|, )(\w+ {name})\b", r"\1inout \2", parameters)
            assert count == 1, (function, name)
        text = text.replace(f"{function}({signature[1]})", f"{function}({parameters})")
    text = text.replace(": SV_VertexID", ": SV_VulkanVertexID")
    text = text.replace(": SV_InstanceID", ": SV_VulkanInstanceID")
    # WGSL's zero-value constructor `T()`.
    text = re.sub(r"\bdjk_make_(\w+)\(\)", r"(\1)0", text)
    for name in floats:
        text = text.replace(f"RWStructuredBuffer<float> {name} ", f"RWStructuredBuffer<Atomic<float>> {name} ")
    include = '#include "full_compat.slang"\n'
    preamble, body = text.split("\n", 3)[3].split(include, 1)
    multisampled = ("float textureLoad(Texture2DMS<float> tex, int2 p, int index) { return tex.Load(p, index); }\n"
                    if "Texture2DMS<float>" in body else "")
    helpers = multisampled + _integer_textures(body) + _storage_dimensions(body) + "".join(
        code for name, code in HELPERS.items() if re.search(rf"\b{name}\(", body))
    if "RWTexture2D<float2>" in body:
        helpers = "float4 textureLoad(RWTexture2D<float2> tex, int2 p) { return float4(tex[p], 0.0, 1.0); }\n" + helpers
    markers = "// DJK_ROW_MAJOR\n"
    if ray_query:
        # The loader compiles these as SPIR-V 1.4, which ray query needs.
        markers += "// DJK_RAY_QUERY\n"
        helpers = RAY_INTERSECTION + helpers
    if parts:
        return helpers, preamble + body
    return header + markers + preamble + include + helpers + body


def write(path, text):
    path.write_text(text, encoding="utf-8", newline="\n")
    print(path.name, len(text.splitlines()), "lines")
