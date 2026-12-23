"""Offline public BSP module probe. Requires Python 3.12+ and Slang 2026.8."""
import argparse
import ctypes as ct
from collections import Counter
import json
import re
from contextlib import ExitStack
from pathlib import Path
from statistics import median
import subprocess
import tempfile
import time
import zlib


def slot_code(path):
    """Unmapped SPIR-V of a world_spirv/slang slot: legacy inline (code + 32-byte
    checksum) or a DJKSPVR1 reference to a deflated blobs/<sha256>.spvz."""
    blob = path.read_bytes()
    if len(blob) == 72 and blob.startswith(b"DJKSPVR1"):
        return zlib.decompress((path.parent / "blobs" / f"{blob[8:40].hex()}.spvz").read_bytes(), -15)
    return blob[:-32]


ROOT = Path(__file__).resolve().parents[2]
BSP = ROOT / "crates/jka-client-core/src/shader_modules/slang/bsp"
ENTRY = "fs_world_minimal"
FLAGS = ["-matrix-layout-row-major", "-O2"]
SPV = ["-target", "spirv", "-profile", "spirv_1_3",
       "-emit-spirv-directly", "-fvk-use-entrypoint-name", "-fvk-use-gl-layout"]


def session_compiler(directory, files):
    """One global session, a fresh compile request per input, like slang_runtime.rs."""
    dll = ct.CDLL(str(directory / "slang-compiler.dll"), winmode=0x900)
    optimizer = ct.CDLL(str(directory / "slang-glslang.dll"), winmode=0x900)
    # Keep both libraries loaded until after all Slang objects have gone away.
    files.callback(lambda: (dll, optimizer))
    ptr, string, status = ct.c_void_p, ct.c_char_p, ct.c_int32
    size = ct.POINTER(ct.c_size_t)

    def bind(name, result, *params):
        fn = getattr(dll, name)
        fn.restype, fn.argtypes = result, params
        return fn

    version = bind("spGetBuildTagString", string)()
    if not version or version.strip().lstrip(b'v') != b'2026.8':
        raise ValueError(f"unexpected Slang DLL {version!r}")
    create = bind("spCreateCompileRequest", ptr, ptr)
    destroy = bind("spDestroyCompileRequest", None, ptr)
    options = bind("spProcessCommandLineArguments", status, ptr, ct.POINTER(string), status)
    compile_request = bind("spCompile", status, ptr)
    diagnostics = bind("spGetDiagnosticOutput", string, ptr)
    module_code = bind("spGetCompileRequestCode", ptr, ptr, size)
    entry_code = bind("spGetEntryPointCode", ptr, ptr, status, size)
    release = bind("spDestroySession", None, ptr)
    start = time.perf_counter()
    session = bind("spCreateSession", ptr, string)(None)
    if not session:
        raise RuntimeError("Slang session creation failed")
    files.callback(release, session)
    print(f"session {version!r} creation {(time.perf_counter()-start)*1000:.2f} ms")

    def compile_to(out, *inputs):
        start = time.perf_counter()
        request = create(session)
        if not request:
            raise RuntimeError("Slang request creation failed")
        try:
            stem = directory / "slang-glslang"
            args = [*inputs, *FLAGS, "-glslang-path", stem, "-spirv-opt-path", stem, "-o", out]
            argv = (string * len(args))(*(str(a).encode() for a in args))
            if options(request, argv, len(args)) < 0 or compile_request(request) < 0:
                raise RuntimeError((diagnostics(request) or b"Slang failure").decode(errors="replace"))
            length = ct.c_size_t()
            data = (entry_code(request, 0, ct.byref(length)) if out.suffix == ".spv"
                    else module_code(request, ct.byref(length)))
            if not data or not length.value:
                raise RuntimeError(f"Slang returned no {out.suffix} data: {diagnostics(request)!r}")
            output = ct.string_at(data, length.value)
        finally:
            destroy(request)
        ms = (time.perf_counter() - start) * 1000
        out.write_bytes(output)
        return ms

    return compile_to


def interface_key(tools, path):
    """Compare locations and descriptor layouts without compiler-assigned IDs."""
    info = json.loads(subprocess.check_output([tools / "spirv-cross.exe", path, "--reflect"]))
    types = info.pop("types", {})

    def shape(value):
        if isinstance(value, dict):
            return {k: shape(v) for k, v in value.items() if k != "name"}
        if isinstance(value, list):
            return [shape(item) for item in value]
        if isinstance(value, str) and value in types:
            return shape(types[value])
        return value

    return {key: sorted(json.dumps(shape(x), sort_keys=True) for x in items)
            for key, items in info.items() if isinstance(items, list)}


def permutations(cache):
    if not cache:
        return [(None, {"DJK_ENABLE_ALPHA_TEST": value}) for value in ("false", "true")]
    rows = []
    for path in sorted(cache.glob("*.key")):
        data = dict(line.split("=", 1) for line in path.read_text(encoding="utf-8").splitlines())
        if data.get("route") != "lean" or data.get("entry") != ENTRY:
            continue
        if data.get("slang") != "2026.8" or data.get("profile") != "spirv_1_3":
            raise ValueError(f"Unexpected compiler or profile in {path}")
        values = {k: v for k, v in data.items() if k.startswith("DJK_")}
        if not values or not all(re.fullmatch(r"DJK_[A-Z0-9_]+", k)
                                 and re.fullmatch(r"true|false|[0-9]+u", v)
                                 for k, v in values.items()):
            raise ValueError(f"Unsupported specialization in {path}")
        rows.append((path, values))
    if not rows or any(row.keys() != rows[0][1].keys() for _, row in rows):
        raise ValueError("Expected lean minimal keys with the same specialization fields")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tools", type=Path, help="Slang 2026.8 and spirv-val directory")
    parser.add_argument("--samples", type=int, default=3)
    parser.add_argument("--runtime", type=Path, help="Use deployed DLLs in this directory in one process")
    parser.add_argument("--keys", type=Path, help="Replay lean fs_world_minimal .key records from world_spirv/slang")
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("samples must be positive")
    compiler = args.tools.resolve() / "slangc.exe"
    validator = args.tools.resolve() / "spirv-val.exe"
    version = subprocess.check_output([compiler, "-version"], stderr=subprocess.STDOUT,
                                      text=True).strip()
    if version.lstrip("v") != "2026.8":
        parser.error(f"unexpected slangc version {version}")

    def compile_to(out, *inputs):
        start = time.perf_counter()
        subprocess.run([compiler, *inputs, *FLAGS, "-o", out], check=True)
        return (time.perf_counter() - start) * 1000

    with ExitStack() as files:
        if args.runtime:
            compile_to = session_compiler(args.runtime.resolve(strict=True), files)
        def scratch(suffix):
            tmp = files.enter_context(tempfile.NamedTemporaryFile(
                suffix=suffix, delete_on_close=False))
            tmp.close()
            return Path(tmp.name)

        direct = BSP / "full_lean_public.slang"
        source = direct.read_text(encoding="utf-8")
        rows = permutations(args.keys)
        shared, exports = [], []
        for key, initial in rows[0][1].items():
            if all(row[key] == initial for _, row in rows):
                shared.append(f"-D{key}={initial}")
                continue
            name = key.removeprefix("DJK_")
            ty = "uint" if initial.endswith("u") else "bool"
            decl = f"static const {ty} {name}"
            anchor = f"{decl} = {key};"
            if source.count(anchor) != 1:
                raise ValueError(f"Missing declaration for {key}")
            source = source.replace(anchor, f"extern {decl};")
            exports.append(f"export {anchor}\n")
        print(f"{len(rows)} permutations, {len(shared)} fixed defines, {len(exports)} link constants")
        module = scratch(".slang")
        # Keep the stage entry in a tiny source wrapper. The CLI doesn't
        # reliably resolve -entry across multiple serialized input modules.
        source = re.sub(r'\[shader\("\w+"\)\]', '', source)
        interface = re.search(r"struct MinimalVertexOut \{.*?\};", source, re.S)[0]
        source = source.replace(interface, "public " + interface.replace("]] ", "]] public "))
        source = source.replace("float4 fs_world_minimal(", "public float4 fs_world_minimal(")
        module.write_text(source.replace(ENTRY, "minimalBody"), encoding="utf-8")
        ir = scratch(".slang-module")
        build = compile_to(ir, module, "-I", BSP, "-module-name", ir.stem, *shared)
        print(f"shared module {ir.stat().st_size} bytes, {build:.2f} ms")
        wrapper = scratch(".slang")
        wrapper.write_text(f"import {ir.stem};\n" + """
[shader("fragment")]
float4 fs_world_minimal(MinimalVertexOut input) : SV_Target0 {
    return minimalBody(input);
}
""", encoding="utf-8")
        inline = scratch(".slang")
        inline.write_text(wrapper.read_text(encoding="utf-8") + "".join(exports),
                          encoding="utf-8")
        results = []
        totals = [0.0, 0.0, 0.0]
        matched = 0
        for path, values in rows:
            value = values["DJK_ENABLE_ALPHA_TEST"]
            defines = [f"-D{k}={v}" for k, v in values.items()]
            const = scratch(".slang")
            const.write_text("".join(exports), encoding="utf-8")
            params = scratch(".slang-module")
            prep = compile_to(params, const, "-module-name", params.stem, *defines)
            arms = [(direct, "-entry", ENTRY, *defines), (wrapper, "-entry", ENTRY, params),
                    (inline, "-entry", ENTRY, *defines)]
            outputs = [scratch(".spv") for _ in arms]
            times = [[] for _ in arms]
            for i in range(args.samples):
                for offset in range(len(arms)):
                    j = (i + offset) % len(arms)
                    times[j].append(compile_to(outputs[j], *arms[j], *SPV))
            for output in outputs:
                subprocess.run([validator, "--target-env", "vulkan1.1", output], check=True)
            a, b, c = (p.read_bytes() for p in outputs)
            for j in range(3):
                totals[j] += median(times[j])
            if path:
                matched += a == slot_code(path.with_suffix(".spv"))
            print(f"alpha={value} constants={params.stat().st_size} B ({prep:.2f} ms), "
                  f"direct={median(times[0]):.2f} ms/{len(a)} B, "
                  f"linked={median(times[1]):.2f} ms/{len(b)} B, identical={a == b}, "
                  f"inline={median(times[2]):.2f} ms/{len(c)} B, same as linked={b == c}")
            if b != c:
                raise SystemExit("Inline constants changed linked output")
            normalized = []
            dis = []
            for output in outputs[:2]:
                clean = scratch(".spv")
                subprocess.run([compiler.with_name("spirv-opt.exe"), "--strip-debug", "--compact-ids",
                                output, "-o", clean], check=True)
                normalized.append(clean.read_bytes())
                dis.append(subprocess.check_output([compiler.with_name("spirv-dis.exe"), clean], text=True).splitlines())
            if interface_key(compiler.parent, outputs[0]) != interface_key(compiler.parent, outputs[1]):
                raise SystemExit("Reflected stage interfaces differ")
            counts = [Counter(re.findall(r"\bOp\w+", "\n".join(lines))) for lines in dis]
            print("reflection matched, direct-only ops:", dict(counts[0] - counts[1]),
                  "linked-only ops:", dict(counts[1] - counts[0]))
            print("OpKill direct/linked:", [row["OpKill"] for row in counts])
            if counts[0]["OpKill"] != counts[1]["OpKill"] or (value == "false" and counts[1]["OpKill"]):
                raise SystemExit("Unexpected alpha discard specialization")
            print("equal after stripping debug and compacting IDs:", normalized[0] == normalized[1])
            results.append(normalized)
        if args.keys:
            print(f"direct matches game bytes {matched}/{len(rows)}")
        print(f"sum of medians direct={totals[0]:.2f} ms inline={totals[2]:.2f} ms "
              f"inline including module={totals[2]+build:.2f} ms")
        if not args.keys and any(off == on for off, on in zip(*results)):
            raise SystemExit("Specialization did not change the output")
        if any(a != b for a, b in results):
            print("Code differs. Keep the module route offline pending visual and GPU checks.")


if __name__ == "__main__":
    main()
