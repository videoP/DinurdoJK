"""Regenerate the Blue Water sky and cloud Slang (bw_*.slang) from the current vendor WGSL.
Run after any change to vendor/blue-water-sea-and-sky/{sky,clouds,shared/render}/shaders:

    python generate_blue_water.py

The vendor WGSL is composed with naga_oil at runtime (`#define_import_path`, named
`#import path::{items}`, `#ifdef`). `compose` mirrors that offline: every reached module
is inlined once, deepest first, and a top-level name that two modules define (naga_oil
keeps them in separate namespaces) is renamed in its owner and in the files importing it
from there. The flat WGSL then goes through wgsl_port.port like the other generators.
The host (renderer/environment/blue_water_slang.rs) picks a file by shader path + defines.
"""
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from wgsl_port import port, write  # noqa: E402

REPO = HERE.parents[5]
VENDOR = REPO / "vendor/blue-water-sea-and-sky"
DIRS = [VENDOR / "sky/shaders", VENDOR / "clouds/shaders", VENDOR / "shared/render/shaders"]


def load(path):
    return path.read_text(encoding="utf-8").replace("\r\n", "\n")


MODULES = {}
for directory in DIRS:
    for file in sorted(directory.glob("*.wgsl")):
        text = load(file)
        match = re.search(r"^#define_import_path\s+(\S+)", text, re.M)
        if match:
            MODULES[match[1]] = text


def preprocess(text, defs):
    """naga_oil's #ifdef / #ifndef / #else / #endif over boolean defines."""
    out, stack, active = [], [], True
    for line in text.split("\n"):
        directive = line.strip()
        if m := re.match(r"#ifdef\s+(\w+)$", directive):
            stack.append((active, m[1] in defs))
            active = active and m[1] in defs
        elif m := re.match(r"#if\s+(\w+)\s*==\s*(true|false)$", directive):
            taken = (m[1] in defs) == (m[2] == "true")
            stack.append((active, taken))
            active = active and taken
        elif m := re.match(r"#ifndef\s+(\w+)$", directive):
            stack.append((active, m[1] not in defs))
            active = active and m[1] not in defs
        elif directive == "#else":
            parent, taken = stack[-1]
            stack[-1] = (parent, not taken)
            active = parent and not taken
        elif directive == "#endif":
            active = stack.pop()[0]
        elif active:
            out.append(line)
    assert not stack, "unbalanced #ifdef"
    return "\n".join(out)


IMPORT = re.compile(r"^#import\s+([\w:]+?)::(\{[^}]*\}|\w+)\s*$", re.M)


def imports(text):
    """[(module path, [items])] of a preprocessed file."""
    result = []
    for m in IMPORT.finditer(text):
        items = [i.strip() for i in m[2].strip("{}").split(",") if i.strip()]
        result.append((m[1], items))
    return result


def top_level(text):
    """Names a file declares at brace depth 0."""
    names, depth = [], 0
    code = re.sub(r"//[^\n]*", "", text)
    for line in code.split("\n"):
        if depth == 0:
            m = re.match(r"\s*(?:@\w+(?:\([^)]*\))?\s*)*(fn|struct|const|override|alias|var(?:<[^>]*>)?)\s+(\w+)", line)
            if m:
                names.append(m[2])
        depth += line.count("{") - line.count("}")
    return names


def mangle(path):
    return path.replace("::", "_")


def rename(text, old, new):
    """Rename an identifier, never a member access or a struct field declaration."""
    text = re.sub(rf"(\b(?:const|override|alias)\s+|\bvar(?:<[^>]*>)?\s+){old}\b", rf"\g<1>{new}", text)
    return re.sub(rf"(?<![\w.]){old}\b(?!\s*:(?!:))", new, text)


def source_path(path):
    """Vendor-relative, or repo-relative for the JKA host's own sky shaders (crates/...)."""
    return REPO / path if path.startswith("crates/") else VENDOR / path


def compose(path, defs=()):
    """The flat WGSL of an entry file under `defs`, as naga_oil composes it."""
    defs = set(defs)
    entry = preprocess(load(source_path(path)), defs)
    order, seen = [], set()

    def visit(module):
        if module in seen:
            return
        seen.add(module)
        text = preprocess(MODULES[module], defs)
        for dependency, _ in imports(text):
            visit(dependency)
        order.append(module)

    for dependency, _ in imports(entry):
        visit(dependency)
    files = [(m, preprocess(MODULES[m], defs)) for m in order] + [("main", entry)]
    owners = {}
    for name, text in files:
        for declared in top_level(text):
            owners.setdefault(declared, []).append(name)
    renamed = {}  # (owner, name) -> new name
    for declared, who in owners.items():
        if len(who) > 1:
            for owner in who:
                if owner != "main":
                    renamed[(owner, declared)] = f"{mangle(owner)}_{declared}"
    out = []
    for name, text in files:
        mapping = {old: new for (owner, old), new in renamed.items() if owner == name}
        for module, items in imports(text):
            for item in items:
                if (module, item) in renamed:
                    mapping[item] = renamed[(module, item)]
        for old, new in mapping.items():
            text = rename(text, old, new)
        text = re.sub(r"^#(?:define_import_path|import)\b.*$", "", text, flags=re.M)
        out.append(f"// ---- {name} ----\n{text}")
    return "\n".join(out), {k: v for k, v in renamed.items()}


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "--collisions":
    for path in sys.argv[2:]:
        _, renamed = compose(path)
        print(path, sorted(renamed.items()))
    sys.exit(0)


HOST = "crates/jka-client-core/src/renderer/environment/"
# (WGSL, naga_oil defines) for every sky and cloud pipeline JKA builds.
# Weather (rain, splashes, bolt) is not here: it stays WGSL until ported on its own.
VARIANTS = [
    # The JKA host's BSP sky: cached faces, live dome while the sky time changes, cube bake.
    (HOST + "blue_water_sky_cached.wgsl", ()),
    (HOST + "blue_water_sky_cached.wgsl", ("SKY_SDR",)),
    (HOST + "blue_water_sky_cached.wgsl", ("SKY_LIVE",)),
    (HOST + "blue_water_sky_cached.wgsl", ("SKY_LIVE", "SKY_SDR")),
    (HOST + "blue_water_sky_cube.wgsl", ()),
    ("sky/shaders/precompute.wgsl", ()),
    ("sky/shaders/milky_way.wgsl", ()),
    ("sky/shaders/environment_bake.wgsl", ()),
    ("sky/shaders/environment_bake.wgsl", ("CLOUDS",)),
    ("sky/shaders/prefilter.wgsl", ()),
    ("sky/shaders/sky_mean.wgsl", ()),
    ("sky/shaders/dome.wgsl", ()),
    ("sky/shaders/dome.wgsl", ("CLOUDS",)),
    ("clouds/shaders/noise.wgsl", ()),
    ("clouds/shaders/detail_noise.wgsl", ()),
    ("clouds/shaders/shadow_pass.wgsl", ()),
    ("clouds/shaders/shadow_resolve.wgsl", ()),
    ("clouds/shaders/ground.wgsl", ()),
    ("clouds/shaders/ground_blend.wgsl", ()),
    ("clouds/shaders/march_pass.wgsl", ()),
    ("clouds/shaders/panorama_capture.wgsl", ("PANORAMA_CAPTURE",)),
    ("clouds/shaders/resolve.wgsl", ()),
    ("clouds/shaders/composite.wgsl", ()),
    ("clouds/shaders/haze.wgsl", ()),
    ("clouds/shaders/aerial.wgsl", ()),
]


def output_name(path, defs):
    crate, file = ("jka", path.rsplit("/", 1)[1]) if path.startswith("crates/") else path.split("/")[0::2]
    suffix = "".join(f"_{d.lower()}" for d in defs if d.lower() != file[:-5])
    return f"bw_{crate}_{file[:-5]}{suffix}.slang"


# Matrix products the translator leaves as `*` (it converts only a named matrix times a vector).
# In the ports' convention (WGSL columns stored as Slang rows) WGSL `A * v` is `mul(v, A)` and
# `v * A` is `mul(A, v)`. The vendor WGSL has no matrix-times-matrix product (Slang's `*` would
# be element-wise there); recheck that when the sources change.
PRODUCTS = [
    (r"\btranspose\((\w+)\)\s*\*\s*(\w+)", r"mul(\2, transpose(\1))"),  # composite, march_pass, resolve
    (r"\b(\w+)\s*\*\s*clouds\.channels\b", r"mul(clouds.channels, \1)"),  # field.wgsl weather texel
]


def fix_products(text):
    for pattern, replacement in PRODUCTS:
        text = re.sub(pattern, replacement, text)
    return text


def main():
    for path, defs in VARIANTS:
        flat, _ = compose(path, defs)
        shown = path if path.startswith("crates/") else f"vendor/blue-water-sea-and-sky/{path}"
        header = (f"// Generated by generate_blue_water.py from {shown}"
                  f"{' with ' + ', '.join(defs) if defs else ''}. Do not edit; rerun the generator.\n")
        write(HERE / output_name(path, defs), fix_products(port(flat, path, header)))


if __name__ == "__main__":
    main()
