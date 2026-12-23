#!/usr/bin/env python3
"""Offline importer for the authored corals (Development Docs/Patch20/Corals.zip and "Corals 2.zip":
one GLB + textures/ each).

    python import_corals.py <dir of Corals.zip> <dir of Corals 2.zip> [--out <dir>] [--albedo 2048] [--normal 1024]

The packs are imported in the order given (shape ids and texture layers follow it), so keep the order
stable. Each directory holds one .glb and its textures/.

Needs numpy, scipy, Pillow and meshoptimizer (`pip install meshoptimizer`).

The GLB is nine "sheets": every sheet lays out several individually modelled corals (each placed a few
times with different scale and spin; sheets 1/2, 3/4 and 5/6 repeat the same shapes with another
metal-roughness map). This tool welds each sheet, takes one instance of every distinct shape (shape =
triangle count + UV footprint), puts its base on the origin and writes:

  models/reef/corals.bin            reef mesh records (per mesh: nv, ni (u32 LE), nv x 40-byte
                                    vertices (pos3, normal3, data4 = texture set, ao, u, v), ni indices).
                                    Three LODs per shape: LOD0 is the authored mesh, LOD1/LOD2 are
                                    meshoptimizer simplifications (small cutout cards keep one mesh) with
                                    open borders locked and a tight error bound; each shape's switch
                                    distances follow from the error meshoptimizer reports (see LOD_PIXEL).
  textures/reef/corals_albedo.dds   BC3 sRGB 2D array (one layer per texture set; alpha = cutout where the
                                    material is alpha-masked, else the authored metallic: blue of the
                                    metallic-roughness map times metallicFactor), full mip chain
  textures/reef/corals_normal.dds   BC5 2D array, tangent-space xy (glTF: +Y up), full mip chain
  textures/reef/corals_material.dds BC3 sRGB 2D array: rgb = the authored emissive ("illum") map, a =
                                    roughness (G of the authored metallic-roughness map), full mip chain
  corals_species.rs                 the species table (copy next to mod.rs; mesh ids index corals.bin)

and zips the first four as <out>/dinurdo-corals.pk4, which is merged into assets/dinurdo-assets.pk4 with scripts/pk4_merge.py (corals have no separate pack). Only what the assets author is stored: roughness, the
metallic channel (metallicFactor 0 on every material but the shells of pack 2, so metalness exists only
there), the emissive maps and the normals. The red channel is a flat 1 (no occlusion) and no height map
exists, so there is no parallax. The materials are asserted to carry exactly those factors.
"""
import argparse, ctypes, hashlib, json, re, struct, sys, zipfile
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
import meshoptimizer

Image.MAX_IMAGE_PIXELS = None
HERE = Path(__file__).resolve().parent
OUT_QPATHS = {"mesh": "models/reef/corals.bin", "albedo": "textures/reef/corals_albedo.dds",
              "normal": "textures/reef/corals_normal.dds", "material": "textures/reef/corals_material.dds"}

# growth form of each distinct shape, keyed (pack, sheet, triangles); decided by looking at the sheets.
# class -> (stock species it stands in for, target radius range in metres)
FORMS = {
    "massive":   (["boulder", "lobes", "starlet", "knobby"], (0.30, 0.75)),
    "brain":     (["brain", "brainWide"], (0.35, 0.80)),
    "pillar":    (["pillar"], (0.25, 0.60)),
    "branching": (["elkhorn", "staghorn", "finger", "fire"], (0.30, 0.75)),
    "plate":     (["plate", "wallPlate", "lettuce"], (0.35, 0.90)),
    "card":      ([], (0.30, 0.70)),   # flat alpha cut-outs: fans, leaves, plate cards
    "vase":      (["barrel", "tube", "vase", "barrelDeep"], (0.25, 0.60)),
    "rod":       (["rod", "whip", "wire", "blackCoral"], (0.35, 0.80)),
    "shell":     (["boulder"], (0.10, 0.28)),   # no stock counterpart: seabed scatter at the boulders' share
    "weed":      (["rope"], (0.25, 0.60)),      # no stock counterpart: the rope sponges' share
}
# Tidewater's per-species placement (tilt toward the seabed normal, burial, vertical / horizontal stretch).
# Each growth form inherits the mean of the stock species listed for it in FORMS.
STOCK_PLACEMENT = {
    "boulder": (0.6, 0.05, (0.6, 1.1), (0.85, 1.2)), "lobes": (0.4, 0.03, (0.8, 1.3), (0.85, 1.2)),
    "brain": (0.7, 0.04, (0.75, 1.15), (0.85, 1.2)), "brainWide": (0.6, 0.05, (0.6, 1.0), (0.85, 1.2)),
    "starlet": (0.7, 0.05, (0.7, 1.1), (0.85, 1.2)), "knobby": (0.7, 0.05, (0.6, 1.1), (0.8, 1.25)),
    "pillar": (0.1, 0.02, (0.8, 1.2), (0.9, 1.1)), "elkhorn": (0.2, 0.03, (0.7, 1.0), (0.85, 1.2)),
    "staghorn": (0.15, 0.03, (0.8, 1.2), (0.85, 1.2)), "finger": (0.5, 0.02, (0.8, 1.3), (0.85, 1.2)),
    "fire": (0.4, 0.02, (0.8, 1.2), (0.85, 1.2)), "plate": (0.5, 0.02, (0.8, 1.2), (0.85, 1.2)),
    "rod": (0.15, 0.01, (0.8, 1.2), (0.8, 1.2)), "whip": (0.1, 0.01, (0.8, 1.2), (0.8, 1.2)),
    "fan": (0.1, 0.01, (0.85, 1.15), (0.85, 1.15)), "plume": (0.1, 0.01, (0.85, 1.2), (0.85, 1.15)),
    "lettuce": (0.4, 0.02, (0.8, 1.25), (0.85, 1.2)), "wallPlate": (0.7, 0.02, (0.8, 1.15), (0.85, 1.2)),
    "wire": (0.55, 0.01, (0.9, 1.1), (0.9, 1.1)), "blackCoral": (0.4, 0.01, (0.85, 1.15), (0.85, 1.15)),
    "barrel": (0.2, 0.04, (0.8, 1.2), (0.9, 1.1)), "tube": (0.2, 0.02, (0.8, 1.3), (0.9, 1.1)),
    "vase": (0.2, 0.02, (0.8, 1.2), (0.9, 1.1)), "rope": (0.5, 0.0, (0.9, 1.1), (0.9, 1.1)),
    "barrelDeep": (0.25, 0.04, (0.85, 1.25), (0.9, 1.1)),
}
def form_placement(form):
    names = FORMS[form][0] or ["fan", "plume", "lettuce"]   # alpha-cut cards stand in for the fans and leaves
    rows = [STOCK_PLACEMENT[n] for n in names]
    mean = lambda f: sum(f(r) for r in rows) / len(rows)
    return (mean(lambda r: r[0]), mean(lambda r: r[1]), (mean(lambda r: r[2][0]), mean(lambda r: r[2][1])),
            (mean(lambda r: r[3][0]), mean(lambda r: r[3][1])))

CARD_SHARE = 0.25  # cards' total weight, as a share of the plate form's
SHAPE_FORM = {
    (0, 1, 3294): "massive", (0, 1, 3035): "brain", (0, 1, 1786): "brain", (0, 1, 1700): "massive", (0, 1, 1344): "massive",
    (0, 1, 911): "massive", (0, 1, 465): "pillar", (0, 1, 367): "pillar",
    (0, 5, 3076): "pillar", (0, 5, 2688): "pillar", (0, 5, 2308): "branching", (0, 5, 1664): "branching",
    (0, 5, 1274): "branching", (0, 5, 866): "branching", (0, 5, 676): "branching", (0, 5, 650): "pillar",
    (0, 3, 2150): "plate", (0, 3, 2090): "plate", (0, 3, 2044): "plate", (0, 3, 1754): "plate", (0, 3, 1450): "plate",
    (0, 3, 926): "plate", (0, 3, 892): "plate", (0, 3, 888): "plate", (0, 4, 390): "plate", (0, 4, 388): "plate", (0, 4, 334): "plate",
    (0, 0, 350): "massive",
    # pack 2 (Corals 2.glb): shells and a starfish, cone/cup/vase/rod corals, tussocks, seaweeds
    (1, 0, 4200): "shell", (1, 0, 2708): "shell", (1, 0, 2614): "shell", (1, 0, 2566): "shell", (1, 0, 1964): "shell",
    (1, 0, 1940): "shell", (1, 0, 1400): "shell", (1, 0, 664): "shell", (1, 0, 466): "shell",
    (1, 2, 3866): "branching", (1, 2, 3302): "branching",
    (1, 3, 3866): "branching", (1, 3, 3302): "branching",
    (1, 3, 1108): "plate", (1, 3, 852): "plate", (1, 3, 834): "plate",
    (1, 3, 830): "vase", (1, 3, 614): "vase",
    (1, 3, 586): "rod", (1, 3, 522): "rod", (1, 3, 230): "rod",
    (1, 4, 1786): "massive", (1, 4, 1726): "massive", (1, 4, 1592): "massive", (1, 4, 1228): "massive",
    (1, 5, 72): "weed", (1, 5, 60): "weed", (1, 5, 51): "weed", (1, 5, 40): "weed", (1, 5, 39): "weed",
    (1, 6, 464): "brain", (1, 6, 142): "brain", (1, 6, 72): "vase",
}
# components that are not placeable colonies: a 64-triangle icosphere, two 8 m kelp stalks, and the
# 4-16 triangle blades and tufts that make up the seaweed and tussock beds (a lone blade is not a plant)
SKIP = {(1, 0, 64), (1, 5, 172), (1, 5, 16), (1, 5, 4), (1, 6, 11), (1, 6, 9), (1, 6, 4)}


MR_PATHS = {}


# ---------------------------------------------------------------- glTF
def read_glb(path):
    data = path.read_bytes()
    jl, = struct.unpack("<I", data[12:16])
    doc = json.loads(data[20:20 + jl])
    off = 20 + jl
    bl, = struct.unpack("<I", data[off:off + 4])
    return doc, data[off + 8:off + 8 + bl]


def accessor(doc, blob, index):
    a = doc["accessors"][index]
    view = doc["bufferViews"][a["bufferView"]]
    comp = {5126: "<f4", 5123: "<u2", 5125: "<u4", 5121: "u1"}[a["componentType"]]
    n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    item = np.dtype(comp).itemsize * n
    stride = view.get("byteStride", item)
    start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
    raw = np.frombuffer(blob, dtype=np.uint8, count=stride * (a["count"] - 1) + item, offset=start)
    rows = np.lib.stride_tricks.as_strided(raw, shape=(a["count"], item), strides=(stride, 1))
    out = np.ascontiguousarray(rows).view(comp).reshape(a["count"], n)
    return out if n > 1 else out.reshape(-1)


def components(positions, indices):
    """Triangle labels of the position-welded connected pieces (UV seams do not split a piece)."""
    q = np.round(positions / 1e-4).astype(np.int64)
    _, inv = np.unique(q, axis=0, return_inverse=True)
    inv = inv.ravel()
    w = inv[indices]
    n = inv.max() + 1
    e = np.concatenate([w[:, [0, 1]], w[:, [1, 2]]])
    _, lab = connected_components(coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), shape=(n, n)), directed=False)
    return lab[w[:, 0]]


# ---------------------------------------------------------------- shapes
class Shape:
    pass


def collect_shapes(doc, blob, root, pack):
    tex = doc["textures"]
    img = doc["images"]
    uri = lambda t: str(root / img[tex[t["index"]]["source"]]["uri"])  # full path: the packs have separate texture folders
    shapes, seen = [], {}
    for mi, mesh in enumerate(doc["meshes"]):
        prim = mesh["primitives"][0]
        mat = doc["materials"][prim["material"]]
        pbr = mat["pbrMetallicRoughness"]
        assert pbr.get("metallicFactor") in (0, 1) and pbr.get("roughnessFactor") == 1 and mat.get("emissiveFactor") == [1, 1, 1], \
            f"material {prim['material']} carries factors the importer does not apply"
        metal = float(pbr["metallicFactor"])
        mr_uri = uri(pbr["metallicRoughnessTexture"])
        mr_hash = hashlib.md5(Path(mr_uri).read_bytes()).hexdigest()[:8]
        MR_PATHS.setdefault(mr_hash, mr_uri)  # twin sheets carry byte-identical maps under different names
        set_key = (uri(pbr["baseColorTexture"]), uri(mat["normalTexture"]), mr_hash, uri(mat["emissiveTexture"]), metal)
        masked = mat.get("alphaMode") == "MASK"
        P = accessor(doc, blob, prim["attributes"]["POSITION"]).astype(np.float64)
        N = accessor(doc, blob, prim["attributes"]["NORMAL"]).astype(np.float64)
        UV = accessor(doc, blob, prim["attributes"]["TEXCOORD_0"]).astype(np.float64)
        I = accessor(doc, blob, prim["indices"]).reshape(-1, 3).astype(np.int64)
        label = components(P, I)
        groups = {}
        for k in np.unique(label):
            tris = I[label == k]
            verts = np.unique(tris)
            ext = P[verts].max(0) - P[verts].min(0)
            if len(tris) < 4 or ext.max() < 0.05 or (pack, mi, len(tris)) in SKIP:
                continue  # registration marks on the sheet, or not a placeable colony
            uv = UV[verts]
            key = (set_key, len(tris), tuple(np.round(uv.min(0), 2)), tuple(np.round(uv.max(0), 2)))
            groups.setdefault(key, []).append((k, ext.prod()))
        for key, members in groups.items():
            if key in seen:
                continue  # the same shape on a twin sheet
            seen[key] = True
            members.sort(key=lambda m: m[1])
            k = members[len(members) // 2][0]  # median-sized instance
            tris = I[label == k]
            verts = np.unique(tris)
            remap = np.full(len(P), -1, np.int64)
            remap[verts] = np.arange(len(verts))
            s = Shape()
            s.pack, s.sheet, s.tris_count, s.masked, s.set_key = pack, mi, len(tris), masked, set_key
            p = P[verts].copy()
            lo, hi = p.min(0), p.max(0)
            p[:, 0] -= (lo[0] + hi[0]) / 2
            p[:, 2] -= (lo[2] + hi[2]) / 2
            p[:, 1] -= lo[1]
            s.p, s.n, s.uv, s.idx = p, N[verts], UV[verts], remap[tris]
            shapes.append(s)
    return shapes


# LOD switch rule: a simplified mesh is used from the distance at which its geometric error (meshoptimizer's
# result_error, relative to the mesh extent) projects to LOD_PIXEL of the screen height at a 90 degree vertical
# field of view and 1080 lines: error / distance <= 2 * tan(45 deg) / 1080 radians per pixel. In radii, so it
# holds for every instance scale; r_lodscale still scales it at runtime (reef.rs).
LOD_PIXEL = 1.0
PIXEL_ANGLE = 2.0 / 1080.0
# (triangle ratio, relative error bound) of LOD1 and LOD2. The error bound wins: meshoptimizer stops at it.
LOD1_TARGET = (0.5, 0.008)
LOD2_TARGET = (0.2, 0.025)


def simplify(shape, ratio, error):
    """(indices, relative error) of a simplified copy (same vertex array). Open borders are locked so plates,
    fans and cards keep their outline; UV seams are not borders (meshoptimizer welds by position)."""
    count = len(shape.idx) * 3
    target = max(int(count * ratio) // 3 * 3, 24 * 3)
    if target >= count:
        return shape.idx, 0.0
    attrs = np.ascontiguousarray(np.hstack([shape.n, shape.uv]).astype(np.float32))
    dst = np.zeros(count, np.uint32)
    result = np.zeros(1, np.float32)
    n = meshoptimizer.simplify_with_attributes(
        dst, shape.idx.astype(np.uint32).ravel(), np.ascontiguousarray(shape.p.astype(np.float32)), attrs,
        # Light attribute weights: at 0.5/1.0 normals and UVs spent half the error budget (LOD1 kept ~95% of the
        # triangles); at 0.1 result_error tracks the geometric error, so the switch distances stay honest.
        np.array([0.1, 0.1, 0.1, 0.1, 0.1], np.float32), target_index_count=target,
        target_error=ctypes.c_float(error),  # the wrapper passes it straight to ctypes, which has no argtypes
        options=meshoptimizer.SIMPLIFY_LOCK_BORDER, result_error=result)
    return dst[:n].astype(np.int64).reshape(-1, 3), float(result[0])


def switch_radii(shape, error, radius):
    """Distance in radii from which a mesh with this relative error stays under LOD_PIXEL (see above).
    meshopt_simplifyScale: the error is relative to the largest bounding-box extent."""
    extent = float((shape.p.max(0) - shape.p.min(0)).max())
    return error * extent / (LOD_PIXEL * PIXEL_ANGLE) / radius


def pack_mesh(shape, idx, layer, flip):
    used = np.unique(idx)
    remap = np.full(len(shape.p), -1, np.int64)
    remap[used] = np.arange(len(used))
    v = np.zeros((len(used), 10), "<f4")
    v[:, 0:3] = shape.p[used]
    v[:, 3:6] = shape.n[used]
    v[:, 6] = layer
    v[:, 7] = 1.0
    v[:, 8:10] = shape.uv[used]
    tri = remap[idx]
    if flip:
        tri = tri[:, [0, 2, 1]]
    return struct.pack("<II", len(used), tri.size) + v.tobytes() + tri.astype("<u4").tobytes()


# ---------------------------------------------------------------- textures
def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4).astype(np.float32)


def linear_to_srgb(c):
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055).astype(np.float32)


def box(a):
    return a.reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2, -1).mean((1, 3))


def coverage_fix(alpha, target, cutoff=0.5):
    """Scale alpha so the share above the cutoff matches the top level's (thin lattices survive mips)."""
    lo, hi = 0.5, 4.0
    for _ in range(12):
        mid = (lo + hi) / 2
        if (np.clip(alpha * mid, 0, 1) > cutoff).mean() < target:
            lo = mid
        else:
            hi = mid
    return np.clip(alpha * hi, 0, 1)


def albedo_chain(path, masked, size, mr_path=None, metal=0.0):
    """Alpha is the cutout where masked; otherwise the authored metallic (blue of the metallic-roughness map
    times metallicFactor; 0 where the factor is 0)."""
    im = Image.open(path).convert("RGBA")
    a = np.asarray(im, np.uint8)
    rgb = srgb_to_linear(a[..., :3] / 255.0)
    if masked:
        alpha = (a[..., 3:4] / 255.0).astype(np.float32)
    elif metal > 0:
        m = Image.open(mr_path).convert("RGB").split()[2].resize(im.size, Image.BILINEAR)
        alpha = (np.asarray(m, np.float32)[..., None] / 255.0 * metal).astype(np.float32)
    else:
        alpha = np.zeros(a.shape[:2] + (1,), np.float32)
    coverage = (alpha > 0.5).mean()
    levels = []
    while True:
        h = rgb.shape[0]
        if h <= size:
            if masked:
                keep = alpha[..., 0] > 0.02
                if (~keep).any() and keep.any() and h >= 64:
                    # colour bleed into the empty texels (no dark fringe under bilinear filtering)
                    _, (iy, ix) = distance_transform_edt(~keep, return_indices=True)
                    rgb = rgb[iy, ix]
                a2 = coverage_fix(alpha, coverage) if h < size else alpha
            else:
                a2 = alpha
            levels.append(np.concatenate([linear_to_srgb(rgb), a2], -1))
        if h == 1:
            break
        if masked:
            den = box(alpha)
            rgb = np.where(den > 1e-6, box(rgb * alpha) / np.maximum(den, 1e-6), box(rgb))
            alpha = den
        else:
            rgb = box(rgb)
            alpha = box(alpha)
    return [np.clip(np.round(l * 255), 0, 255).astype(np.uint8) for l in levels]


def normal_chain(path, size):
    a = np.asarray(Image.open(path).convert("RGB"), np.uint8)[..., :2].astype(np.float32) / 255.0 * 2 - 1
    levels = []
    while True:
        h = a.shape[0]
        if h <= size:
            levels.append(np.clip(np.round((a * 0.5 + 0.5) * 255), 0, 255).astype(np.uint8))
        if h == 1:
            break
        a = box(a)  # averaged xy: shorter vectors flatten distant relief
    return levels


def material_chain(emissive_path, mr_path, size):
    """rgb = emissive (sRGB, averaged in linear light), a = roughness (G of the glTF metallic-roughness map)."""
    e = srgb_to_linear(np.asarray(Image.open(emissive_path).convert("RGB"), np.uint8) / 255.0)
    r = (np.asarray(Image.open(mr_path).convert("RGB"), np.uint8)[..., 1:2] / 255.0).astype(np.float32)
    lv = {}
    for name, a in (("e", e), ("r", r)):
        out = {}
        while True:
            h = a.shape[0]
            if h <= size:
                out[h] = a
            if h == 1:
                break
            a = box(a)
        lv[name] = out
    levels = []
    for h in sorted(lv["e"], reverse=True):
        rgba = np.concatenate([linear_to_srgb(lv["e"][h]), lv["r"][h]], -1)
        levels.append(np.clip(np.round(rgba * 255), 0, 255).astype(np.uint8))
    return levels


def blocks(img):
    h, w, c = img.shape
    ph, pw = max(4, (h + 3) // 4 * 4), max(4, (w + 3) // 4 * 4)
    img = np.pad(img, ((0, ph - h), (0, pw - w), (0, 0)), mode="edge")
    return img.reshape(ph // 4, 4, pw // 4, 4, c).transpose(0, 2, 1, 3, 4).reshape(-1, 16, c)


def bc4(v):
    v = v.astype(np.float32)
    e0 = np.round(v.max(1))
    e1 = np.round(v.min(1))
    pal = np.stack([e0, e1] + [((7 - i) * e0 + i * e1) / 7 for i in range(1, 7)], 1)
    idx = np.abs(v[:, :, None] - pal[:, None, :]).argmin(2)
    idx[e0 == e1] = 0
    bits = np.zeros(len(v), np.uint64)
    for i in range(16):
        bits |= idx[:, i].astype(np.uint64) << np.uint64(3 * i)
    out = np.zeros((len(v), 8), np.uint8)
    out[:, 0], out[:, 1] = e0, e1
    for i in range(6):
        out[:, 2 + i] = ((bits >> np.uint64(8 * i)) & np.uint64(255)).astype(np.uint8)
    return out


def q565(c):
    c = np.clip(c, 0, 255)
    r, g, b = np.round(c[:, 0] / 255 * 31), np.round(c[:, 1] / 255 * 63), np.round(c[:, 2] / 255 * 31)
    return (r.astype(np.uint16) << 11) | (g.astype(np.uint16) << 5) | b.astype(np.uint16)


def d565(q):
    return np.stack([((q >> 11) & 31) * 255 / 31, ((q >> 5) & 63) * 255 / 63, (q & 31) * 255 / 31], 1).astype(np.float32)


def bc1(rgb):
    rgb = rgb.astype(np.float32)
    mean = rgb.mean(1, keepdims=True)
    d = rgb - mean
    cov = np.einsum("nki,nkj->nij", d, d)
    axis = np.ones((len(rgb), 3), np.float32)
    for _ in range(4):
        axis = np.einsum("nij,nj->ni", cov, axis)
        axis /= np.linalg.norm(axis, axis=1, keepdims=True) + 1e-12
    t = np.einsum("nki,ni->nk", d, axis)
    hi = mean[:, 0] + axis * t.max(1)[:, None]
    lo = mean[:, 0] + axis * t.min(1)[:, None]
    c0, c1 = q565(hi), q565(lo)
    swap = c0 < c1
    c0, c1 = np.where(swap, c1, c0), np.where(swap, c0, c1)
    a, b = d565(c0), d565(c1)
    pal = np.stack([a, b, (2 * a + b) / 3, (a + 2 * b) / 3], 1)
    idx = ((rgb[:, :, None, :] - pal[:, None, :, :]) ** 2).sum(3).argmin(2)
    idx[c0 == c1] = 0
    bits = np.zeros(len(rgb), np.uint32)
    for i in range(16):
        bits |= idx[:, i].astype(np.uint32) << np.uint32(2 * i)
    out = np.zeros((len(rgb), 8), np.uint8)
    out[:, 0], out[:, 1], out[:, 2], out[:, 3] = c0 & 255, c0 >> 8, c1 & 255, c1 >> 8
    for i in range(4):
        out[:, 4 + i] = ((bits >> np.uint32(8 * i)) & np.uint32(255)).astype(np.uint8)
    return out


def encode_level(img, fmt):
    b = blocks(img)
    if fmt == "bc3":
        return np.concatenate([bc4(b[:, :, 3]), bc1(b[:, :, :3])], 1).tobytes()
    return np.concatenate([bc4(b[:, :, 0]), bc4(b[:, :, 1])], 1).tobytes()


def dds_array(layers, fmt, dxgi):
    """DX10 DDS, one array element per layer, each with its full mip chain (layer-major)."""
    mips = len(layers[0])
    h, w = layers[0][0].shape[:2]
    head = bytearray(148)
    head[0:4] = b"DDS "
    struct.pack_into("<I", head, 4, 124)
    struct.pack_into("<I", head, 8, 0x1 | 0x2 | 0x4 | 0x1000 | 0x20000 | 0x80000)
    struct.pack_into("<II", head, 12, h, w)
    struct.pack_into("<I", head, 20, max(1, (w + 3) // 4) * max(1, (h + 3) // 4) * 16)
    struct.pack_into("<II", head, 24, 1, mips)
    struct.pack_into("<I", head, 76, 32)
    struct.pack_into("<I", head, 80, 0x4)
    head[84:88] = b"DX10"
    struct.pack_into("<I", head, 108, 0x1000 | 0x400000 | 0x8)
    struct.pack_into("<IIIII", head, 128, dxgi, 3, 0, len(layers), 0)
    return bytes(head) + b"".join(encode_level(level, fmt) for layer in layers for level in layer)


def psnr_check(layer, fmt, label):
    """Decode the top level back (BC1/BC4 reference decode) and report PSNR."""
    top = layer[0]
    enc = encode_level(top, fmt)
    n = len(enc) // 16
    raw = np.frombuffer(enc, np.uint8).reshape(n, 16)

    def dec4(b):
        e0, e1 = b[:, 0].astype(np.float32), b[:, 1].astype(np.float32)
        pal = np.stack([e0, e1] + [((7 - i) * e0 + i * e1) / 7 for i in range(1, 7)], 1)
        bits = sum(b[:, 2 + i].astype(np.uint64) << np.uint64(8 * i) for i in range(6))
        idx = np.stack([((bits >> np.uint64(3 * i)) & np.uint64(7)).astype(np.int64) for i in range(16)], 1)
        return np.take_along_axis(pal, idx, 1)

    chans = []
    if fmt == "bc5":
        chans = [dec4(raw[:, :8]), dec4(raw[:, 8:])]
    else:
        chans = [dec4(raw[:, :8])]
        c = raw[:, 8:]
        q0 = c[:, 0].astype(np.uint16) | (c[:, 1].astype(np.uint16) << 8)
        q1 = c[:, 2].astype(np.uint16) | (c[:, 3].astype(np.uint16) << 8)
        a, b = d565(q0), d565(q1)
        pal = np.stack([a, b, (2 * a + b) / 3, (a + 2 * b) / 3], 1)
        bits = sum(c[:, 4 + i].astype(np.uint32) << np.uint32(8 * i) for i in range(4))
        idx = np.stack([((bits >> np.uint32(2 * i)) & np.uint32(3)).astype(np.int64) for i in range(16)], 1)
        rgb = np.take_along_axis(pal, idx[:, :, None], 1)
        chans += [rgb[:, :, k] for k in range(3)]
    ref = blocks(top).astype(np.float32)
    order = [0, 1] if fmt == "bc5" else [3, 0, 1, 2]
    err = np.mean([(chans[i] - ref[:, :, o]) ** 2 for i, o in enumerate(order)])
    print(f"  {label}: {fmt} PSNR {10 * np.log10(255 ** 2 / max(err, 1e-9)):.1f} dB")


# ---------------------------------------------------------------- main
# Habitat weights per depth zone (crest, fore, back, patch, deep) of the procedural reef species the authored
# forms stand in for. The reef that carried them is gone; they stay here as the relative share of each form.
STOCK_WEIGHTS = {
    "boulder": [0.027397, 0.065502, 0.037076, 0.057325, 0.046729],
    "rod": [1.407423, 1.782028, 1.356155, 1.722807, 1.216458],
    "whip": [0.161616, 0.264127, 0.344086, 0.306513, 0.23088],
    "wire": [0.0, 0.010159, 0.0, 0.0, 0.277056],
    "blackCoral": [0.0, 0.0, 0.0, 0.0, 0.184704],
    "barrel": [0.0, 0.010917, 0.0, 0.003185, 0.007009],
    "tube": [0.35114, 1.193694, 0.23797, 0.76201, 1.905067],
    "vase": [0.063429, 0.356462, 0.0, 0.23369, 0.577789],
    "barrelDeep": [0.0, 0.0, 0.0, 0.0, 0.03271],
    "rope": [0.126857, 0.33382, 0.186318, 0.311587, 0.432334],
    "lobes": [0.172972, 0.584187, 0.260101, 0.548049, 0.58852],
    "brain": [0.888791, 0.702031, 0.72689, 0.874639, 0.604044],
    "brainWide": [0.133778, 0.178854, 0.131677, 0.192312, 0.118349],
    "starlet": [0.324694, 0.465358, 1.136311, 0.646333, 0.483503],
    "knobby": [1.217261, 0.598305, 0.91132, 0.842243, 0.483503],
    "pillar": [0.001142, 0.004367, 0.001059, 0.001592, 0.0],
    "elkhorn": [0.775312, 0.040514, 0.0, 0.0, 0.0],
    "staghorn": [0.480387, 2.004596, 0.306115, 0.795831, 0.106068],
    "finger": [0.401049, 0.365295, 1.43107, 0.569148, 0.0],
    "fire": [0.687178, 0.092405, 0.186318, 0.155793, 0.0],
    "plate": [0.0, 0.151909, 0.0, 0.082674, 0.420797],
    "wallPlate": [0.0, 0.002183, 0.0, 0.0, 0.739744],
    "lettuce": [0.324694, 0.878854, 0.990555, 0.809846, 1.062633],
}
# Winding of the stock reef meshes the shader's face culling was written for (face normal . vertex normal > 0).
WINDING_SIGN = 1.0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("src", type=Path, nargs="+", help="one directory per pack, each holding a .glb and textures/")
    ap.add_argument("--out", type=Path, default=Path("corals-out"))
    ap.add_argument("--albedo", type=int, default=2048, help="albedo layer size (power of two, <= 4096)")
    ap.add_argument("--normal", type=int, default=1024, help="normal layer size")
    ap.add_argument("--material", type=int, default=1024, help="emissive + roughness layer size")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    shapes = []
    for pack, root in enumerate(args.src):
        doc, blob = read_glb(next(root.glob("*.glb")))
        shapes += collect_shapes(doc, blob, root, pack)
    print(f"{len(shapes)} distinct shapes")
    sets = []
    for s in shapes:
        if s.set_key not in sets:
            sets.append(s.set_key)
    first_id = 0
    sign = WINDING_SIGN
    weights = STOCK_WEIGHTS
    form_weight = {f: np.sum([weights[n] for n in names], 0) if names else np.zeros(5) for f, (names, _) in FORMS.items()}
    form_weight["card"] = form_weight["plate"] * CARD_SHARE
    forms = []
    for s in shapes:
        key = (s.pack, s.sheet, s.tris_count)
        form = "card" if s.masked and key not in SHAPE_FORM else SHAPE_FORM.get(key)
        if form is None:
            # anything unlisted that is alpha-masked is a thin cut-out card
            raise SystemExit(f"unclassified shape: pack {s.pack}, sheet {s.sheet}, {s.tris_count} triangles")
        forms.append(form)
    count = {f: forms.count(f) for f in FORMS}
    pack, rows, next_id = bytearray(), [], first_id
    for si, (s, form) in enumerate(zip(shapes, forms)):
        layer = sets.index(s.set_key)
        face = np.cross(s.p[s.idx[:, 1]] - s.p[s.idx[:, 0]], s.p[s.idx[:, 2]] - s.p[s.idx[:, 0]])
        flip = np.sign(np.einsum("ij,ij->i", face, s.n[s.idx].sum(1)).sum()) != sign
        lods, errors = [s.idx], [0.0]
        if len(s.idx) >= 96:
            for target in (LOD1_TARGET, LOD2_TARGET)[:1 + (len(s.idx) >= 200)]:
                idx, err = simplify(s, *target)
                if len(idx) > 0.9 * len(lods[-1]):
                    continue  # under 10% saved within the error bound: keep the previous mesh
                lods.append(idx); errors.append(err)
        while len(lods) < 3:
            lods.append(lods[-1]); errors.append(errors[-1])
        ids = []
        for k, l in enumerate(lods):
            if k and l is lods[k - 1]:
                ids.append(ids[-1])
                continue
            pack += pack_mesh(s, l, layer, flip)
            ids.append(next_id)
            next_id += 1
        top = float(s.p[:, 1].max())
        radius = float(np.linalg.norm(s.p - np.array([0, top / 2, 0]), axis=1).max())
        # Switch distances (radii); a mesh equal to the previous one never switches. Not past the cull (80).
        d1 = min(max(switch_radii(s, errors[1], radius), 2.0), 80.0)
        d2 = min(max(switch_radii(s, errors[2], radius), d1), 80.0)
        rows.append((s, form, ids, top, radius, [len(l) for l in lods], (d1, d2)))
        print(f"  shape {si:2d} pack {s.pack} sheet {s.sheet} {form:9s} set {layer} tris {[len(l) for l in lods]} "
              f"error {errors[1]:.4f}/{errors[2]:.4f} switch {d1:.1f}/{d2:.1f} radii, radius {radius:.2f} m")
    (args.out / "corals.bin").write_bytes(bytes(pack))
    # species table
    lines = ["// Generated by import_corals.py from Development Docs/Patch20/Corals.zip and Corals 2.zip; do not edit.",
             "// Mesh ids index models/reef/corals.bin (dinurdo-assets.pk4).",
             f"pub(crate) const CORAL_MESHES: usize = {next_id - first_id};",
             f"pub(crate) static CORALS: [Species; {len(rows)}] = ["]
    for n, (s, form, ids, top, radius, tris, (d1, d2)) in enumerate(rows):
        lo, hi = FORMS[form][1]
        w = form_weight[form] / count[form]
        soft = 25 if s.masked else 24
        align, sink, sy, sxz = form_placement(form)
        lines.append(
            f'    Species {{ name: "newCoral{n:02d}_{s.pack}{s.sheet}_{s.tris_count}", surface: {soft}, scale: [{lo / radius:.4f}, {hi / radius:.4f}], '
            f'sy: [{sy[0]:.3f}, {sy[1]:.3f}], sxz: [{sxz[0]:.3f}, {sxz[1]:.3f}], lod: &[{d1:.1f}, {d2:.1f}, 80.0], align: {align:.3f}, '
            f'sink: {sink:.3f}, '
            f'weights: [{", ".join(f"{x:.6f}" for x in w)}], '
            f'variants: &[Variant {{ meshes: &[{", ".join(map(str, ids))}], top: {top:.6f}, radius: {radius:.6f} }}] }},')
    lines.append("];")
    (args.out / "corals_species.rs").write_text("\n".join(lines) + "\n")
    # textures
    albedo, normal, material = [], [], []
    for i, key in enumerate(sets):
        a_uri, n_uri, mr, e_uri, metal = key
        masked = any(s.masked for s in shapes if s.set_key == key)
        print(f"set {i}: {Path(a_uri).name} / {Path(n_uri).name} / {Path(MR_PATHS[mr]).name} / {Path(e_uri).name}"
              f"{' (cutout)' if masked else ''}{f' (metallic x{metal:g})' if metal else ''}")
        albedo.append(albedo_chain(Path(a_uri), masked, args.albedo, Path(MR_PATHS[mr]), metal))
        normal.append(normal_chain(Path(n_uri), args.normal))
        material.append(material_chain(Path(e_uri), Path(MR_PATHS[mr]), args.material))
    psnr_check(albedo[0], "bc3", "albedo layer 0")
    psnr_check(normal[0], "bc5", "normal layer 0")
    psnr_check(material[1], "bc3", "material layer 1")
    albedo_dds = dds_array(albedo, "bc3", 78)   # BC3_UNORM_SRGB
    normal_dds = dds_array(normal, "bc5", 83)   # BC5_UNORM
    material_dds = dds_array(material, "bc3", 78)
    (args.out / "corals_albedo.dds").write_bytes(albedo_dds)
    (args.out / "corals_normal.dds").write_bytes(normal_dds)
    (args.out / "corals_material.dds").write_bytes(material_dds)
    pk4 = args.out / "dinurdo-corals.pk4"
    with zipfile.ZipFile(pk4, "w") as z:
        z.writestr(zipfile.ZipInfo(OUT_QPATHS["mesh"], (2026, 12, 18, 0, 0, 0)), bytes(pack), zipfile.ZIP_DEFLATED, 6)
        z.writestr(zipfile.ZipInfo(OUT_QPATHS["albedo"], (2026, 12, 18, 0, 0, 0)), albedo_dds, zipfile.ZIP_DEFLATED, 1)
        z.writestr(zipfile.ZipInfo(OUT_QPATHS["normal"], (2026, 12, 18, 0, 0, 0)), normal_dds, zipfile.ZIP_DEFLATED, 1)
        z.writestr(zipfile.ZipInfo(OUT_QPATHS["material"], (2026, 12, 18, 0, 0, 0)), material_dds, zipfile.ZIP_DEFLATED, 1)
    print(f"{len(pack) / 1e6:.2f} MB meshes ({next_id - first_id} meshes), albedo {len(albedo_dds) / 1e6:.1f} MB, "
          f"normal {len(normal_dds) / 1e6:.1f} MB, material {len(material_dds) / 1e6:.1f} MB -> {pk4} ({pk4.stat().st_size / 1e6:.1f} MB)")
    print("sha256", hashlib.sha256(pk4.read_bytes()).hexdigest()[:8])


if __name__ == "__main__":
    main()
