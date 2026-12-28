#!/usr/bin/env python3
"""Convert the authored reef fish (Global Reef Fish Pack 24, animated GLB) into the game's pack.

    python import_reef_fish.py <dir of the unzipped pack> --out <dir>

Writes <out>/reef-fish.pk4, to be merged with scripts/pk4_merge.py, holding

  models/fish/reef_fish.bin        meshes (4 LODs per fish) and the baked swim loops, see write_pack
  textures/fish/reef_albedo.dds    BC3 sRGB 2D array, one 1024 layer per fish, alpha = cutout
  textures/fish/reef_normal.dds    BC5 2D array, one 512 layer per fish, tangent-space xy (glTF: +Y up)

Models are normalised to length 1, head towards +Z, centred, like the Tidewater meshes. Needs numpy, scipy, Pillow
and meshoptimizer. The BC encoders and mip chains are the coral importer's.
"""
import argparse
import collections
import ctypes as ct
import json
import multiprocessing as mp
import re
import struct
import sys
import tempfile
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_closing, binary_dilation
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "ocean" / "reef"))
import import_corals as bc  # noqa: E402

FISH = 23  # The final reef model (ocean sunfish) is now supplied by pelagic.bin.
LODS = 4
FRAMES = 160        # per 6.67 s loop: 24 Hz, interpolated in the shader
LOOP_EASE = 24      # samples at twice that rate
ALBEDO, NORMAL = 1024, 512
# Triangle budgets of LOD1..3 and the error each may reach (fraction of the part's extent).
BUDGET = ((1400, 0.02), (420, 0.03), (150, 0.06))
# Thin streamers and forked tails need a few more triangles to hold together: {fish: {level: triangles}}.
MORE = {11: {3: 240}, 14: {3: 240}, 16: {3: 200}, 17: {3: 200}, 21: {1: 1150, 2: 700, 3: 220}}
# A paired fin's simplified triangle further than this from the original surface shows texture it never used.
EXPOSED = 0.010
QPATHS = {"mesh": "models/fish/reef_fish.bin", "albedo": "textures/fish/reef_albedo.dds", "normal": "textures/fish/reef_normal.dds"}


class Glb:
    TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
    WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}

    def __init__(self, root):
        self.root = Path(root)
        data = next(self.root.glob("*.glb")).read_bytes()
        n = struct.unpack_from("<I", data, 12)[0]
        self.doc, self.blob = json.loads(data[20:20 + n]), data[28 + n:]
        self.nodes = self.doc["nodes"]
        self.parent = {c: i for i, x in enumerate(self.nodes) for c in x.get("children", [])}
        self.channels = collections.defaultdict(dict)
        anim = self.doc["animations"][0]
        for c in anim["channels"]:
            self.channels[c["target"]["node"]][c["target"]["path"]] = anim["samplers"][c["sampler"]]
        self.duration = max(self.doc["accessors"][s["input"]]["max"][0] for s in anim["samplers"])

    def read(self, i):
        a = self.doc["accessors"][i]
        v = self.doc["bufferViews"][a["bufferView"]]
        d, w = np.dtype(self.TYPES[a["componentType"]]), self.WIDTH[a["type"]]
        out = np.ndarray((a["count"], w), d, self.blob, v.get("byteOffset", 0) + a.get("byteOffset", 0),
                         (v.get("byteStride") or d.itemsize * w, d.itemsize)).copy()
        return out.astype("f4") / np.iinfo(d).max if a.get("normalized") else out

    def image(self, t):
        return self.root / self.doc["images"][self.doc["textures"][t["index"]]["source"]]["uri"]

    def globals_at(self, wanted, times):
        """Global matrices of the wanted nodes at every time: {node: (T, 4, 4)}."""
        cache = {}

        def track(node, path, default):
            s = self.channels[node].get(path) if node in self.channels else None
            if s is None:
                return np.broadcast_to(np.array(self.nodes[node].get(path, default), float), (len(times), len(default)))
            t, v = self.read(s["input"])[:, 0], self.read(s["output"]).astype(float)
            if path == "rotation":
                for k in range(1, len(v)):
                    if v[k] @ v[k - 1] < 0:
                        v[k] = -v[k]
            out = np.stack([np.interp(times, t, v[:, k]) for k in range(v.shape[1])], 1)
            return out / np.linalg.norm(out, axis=1, keepdims=True) if path == "rotation" else out

        def world(i):
            if i in cache:
                return cache[i]
            if "matrix" in self.nodes[i]:
                m = np.broadcast_to(np.array(self.nodes[i]["matrix"], float).reshape(4, 4).T, (len(times), 4, 4))
            else:
                x, y, z, w = track(i, "rotation", [0, 0, 0, 1]).T
                m = np.zeros((len(times), 4, 4))
                m[:, 0, :3] = np.stack([1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], 1)
                m[:, 1, :3] = np.stack([2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], 1)
                m[:, 2, :3] = np.stack([2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)], 1)
                m[:, :3, :3] *= track(i, "scale", [1, 1, 1])[:, None, :]
                m[:, :3, 3] = track(i, "translation", [0, 0, 0])
                m[:, 3, 3] = 1
            cache[i] = world(self.parent[i]) @ m if i in self.parent else m
            return cache[i]
        return np.stack([world(i) for i in wanted], 1)

    def parts(self, fish):
        """The fish's meshes, largest first (body, then fins)."""
        out = []
        for nd in self.nodes:
            if "mesh" not in nd:
                continue
            skin = self.doc["skins"][nd["skin"]]
            if int(re.match(r"fish(\d+)", self.nodes[skin["joints"][0]]["name"]).group(1)) != fish:
                continue
            p = self.doc["meshes"][nd["mesh"]]["primitives"][0]
            a, m = p["attributes"], self.doc["materials"][p["material"]]
            w = self.read(a["WEIGHTS_0"]).astype(float)
            out.append(dict(pos=self.read(a["POSITION"]).astype("f4"), nor=self.read(a["NORMAL"]).astype("f4"),
                            uv=self.read(a["TEXCOORD_0"]).astype("f4"), jn=self.read(a["JOINTS_0"]).astype(int),
                            w=w / w.sum(1, keepdims=True), idx=self.read(p["indices"]).ravel().astype("u4"),
                            joints=skin["joints"],
                            ibm=self.read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float),
                            albedo=self.image(m["pbrMetallicRoughness"]["baseColorTexture"]),
                            normal=self.image(m["normalTexture"]) if "normalTexture" in m else None, cutout=m.get("alphaMode") == "BLEND"))
        return sorted(out, key=lambda p: -len(p["idx"]))


# --- simplification ---------------------------------------------------------------------------------------------

def load_simplifier():
    # The Python wrapper leaves argtypes unset, so call the library with the real signature.
    from meshoptimizer.simplifier import lib
    f, z, p = lib.meshopt_simplifyWithAttributes, ct.c_size_t, ct.c_void_p
    f.argtypes = [p, p, z, p, z, z, p, z, p, z, p, z, ct.c_float, ct.c_uint, p]
    f.restype = z
    return f


def weld(p, by_uv=True):
    """Merge vertices split only by shading (and, without by_uv, by texture seams)."""
    key = np.round(p["pos"] / np.ptp(p["pos"], 0).max() * 2e4).astype(int)
    if by_uv:
        key = np.hstack([key, np.round(p["uv"] * 1024).astype(int)])
    _, first, inverse = np.unique(key, axis=0, return_index=True, return_inverse=True)
    rep = first[inverse.ravel()]
    n = np.zeros((len(key), 3))
    np.add.at(n, rep, p["nor"])
    n = n[rep]
    length = np.linalg.norm(n, axis=1, keepdims=True)
    q = dict(p, nor=np.where(length > 0.2, n / np.maximum(length, 1e-9), p["nor"]).astype("f4"))
    t = rep[p["idx"]].reshape(-1, 3)
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
    q["idx"] = np.ascontiguousarray(t.ravel().astype("u4"))
    return q


def simplify(p, target, error, uv_weight):
    if target >= len(p["idx"]) // 3:
        return p["idx"]
    # Compact first: an unused duplicate at the same position counts as a seam and blocks the collapse.
    used, idx = np.unique(p["idx"], return_inverse=True)
    idx = np.ascontiguousarray(idx.ravel().astype("u4"))
    pos = np.ascontiguousarray(p["pos"][used])
    attr = np.ascontiguousarray(np.hstack([p["nor"], p["uv"]])[used].astype("f4"))
    weight = np.array([.15, .15, .15, uv_weight, uv_weight], "f4")
    out = np.zeros_like(idx)
    n = load_simplifier()(out.ctypes.data, idx.ctypes.data, len(idx), pos.ctypes.data, len(pos), 12, attr.ctypes.data, 20,
                          weight.ctypes.data, 5, None, target * 3, error, 0, None)
    return used[out[:n]].astype("u4")


def islands(p):
    """Texture islands of the original mesh: {label: (KD tree over positions, vertex ids)}."""
    t = weld(p)["idx"].reshape(-1, 3)
    n, e = len(p["pos"]), np.vstack([t[:, :2], t[:, 1:]])
    label = connected_components(coo_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)), False)[1]
    out = {}
    for l in np.unique(label[t]):
        v = np.unique(t[label[t] == l].ravel()) if (label[t] == l).any() else np.array([], int)
        out[l] = (cKDTree(p["pos"][v]), v)
    return out


def reproject_uv(p, q, idx):
    """The geometry was simplified across texture seams: give each triangle UVs from a single island."""
    trees, ext = islands(p), np.ptp(p["pos"], 0).max()
    src, uv, cache, out = [], [], {}, []
    for tri in idx.reshape(-1, 3):
        best = None
        for tree, v in trees.values():
            d, i = tree.query(p["pos"][tri])
            uvs = p["uv"][v[i]]
            perimeter = sum(np.linalg.norm(uvs[k] - uvs[k - 1]) for k in range(3))
            cost = d.sum() / ext + perimeter * .02 + (1 if perimeter < 1e-6 else 0)
            if best is None or cost < best[0]:
                best = (cost, v[i])
        for corner, wedge in zip(tri, best[1]):
            if (corner, wedge) not in cache:
                cache[corner, wedge] = len(src)
                src.append(corner)
                uv.append(p["uv"][wedge])
            out.append(cache[corner, wedge])
    r = {k: q[k][src] for k in ("pos", "nor", "jn", "w")}
    return dict(q, **r, uv=np.array(uv, "f4"), idx=np.array(out, "u4"))


def build_lods(fish, parts):
    """[level][part]: each a part with its own vertices and indices."""
    total = sum(len(p["idx"]) // 3 for p in parts)
    share = np.array([(len(p["idx"]) / 3) ** .75 for p in parts])  # fins are thin and vanish first
    share /= share.sum()
    levels = [parts]
    for k, (budget, error) in enumerate(BUDGET, 1):
        budget = MORE.get(fish, {}).get(k, min(budget, int(total * .42)))
        level = []
        for p, s in zip(parts, share):
            target = max(12, int(budget * s))
            q = weld(p)
            q["idx"] = simplify(q, target, error, .7)
            if len(q["idx"]) > target * 3 * 1.25:
                joined = weld(p, False)
                idx = simplify(joined, target, error, 0.)
                if len(idx) < len(q["idx"]) * .85:
                    q = reproject_uv(p, joined, idx)
            level.append(q)
        levels.append(level)
    return levels


# --- textures ---------------------------------------------------------------------------------------------------

def uv_raster(p, size):
    """Texels covered by the part's triangles: (mask, bind position per texel)."""
    mask, pos = np.zeros((size, size), bool), np.zeros((size, size, 3), "f4")
    st = p["uv"] * size
    for tri in p["idx"].reshape(-1, 3):
        (ax, ay), (bx, by), (cx, cy) = st[tri]
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-9:
            continue
        x0, x1 = max(int(min(ax, bx, cx)), 0), min(int(max(ax, bx, cx)) + 2, size)
        y0, y1 = max(int(min(ay, by, cy)), 0), min(int(max(ay, by, cy)) + 2, size)
        if x0 >= x1 or y0 >= y1:
            continue
        x, y = np.arange(x0, x1) + .5, (np.arange(y0, y1) + .5)[:, None]
        u = ((by - cy) * (x - cx) + (cx - bx) * (y - cy)) / den
        v = ((cy - ay) * (x - cx) + (ax - cx) * (y - cy)) / den
        inside = (u >= -1e-4) & (v >= -1e-4) & (u + v <= 1 + 1e-4)
        mask[y0:y1, x0:x1] |= inside
        a, b, c = p["pos"][tri]
        pos[y0:y1, x0:x1][inside] = (u[..., None] * a + v[..., None] * b + (1 - u - v)[..., None] * c)[inside]
    return mask, pos


def build_textures(parts, levels, tmp):
    """One albedo and one normal layer for the whole fish. Returns their mip chains and a small report."""
    size = 1024
    cover = [uv_raster(p, size) for p in parts]
    albedo = [np.asarray(Image.open(p["albedo"]).convert("RGBA")).copy() for p in parts]
    for a, p in zip(albedo, parts):
        if not p["cutout"]:
            a[..., 3] = 255
    flat = np.full(albedo[0].shape[:2] + (3,), (128, 128, 255), np.uint8)  # some fins have no normal map
    normal = [np.asarray(Image.open(p["normal"]).convert("RGB")).copy() if p["normal"] else flat.copy() for p in parts]
    up = albedo[0].shape[0] // size
    grow = lambda m: np.repeat(np.repeat(m, up, 0), up, 1)
    out_a, out_n, clash = albedo[0], normal[0], 0.
    for (mask, _), a, n in zip(cover[1:], albedo[1:], normal[1:]):
        both = grow(mask & cover[0][0])
        if both.any():
            clash = max(clash, float((np.abs(a[both].astype(int) - albedo[0][both]).max(1) > 24).sum() / grow(mask).sum()))
        # Fins own their texels plus a margin for filtering, short of the body's.
        own = grow(binary_dilation(mask, iterations=6) & ~(cover[0][0] & ~mask))
        out_a[own], out_n[own] = a[own], n[own]
    # Texels only the simplified levels reach can show the atlas background or stray paint. Cut the ones outside the
    # original's side silhouette (a tail fork filled in): fish are flat across X, and a texel inside the silhouette is
    # left alone, so this cannot open the body. Paired fins stand out of that plane: there, by distance.
    exposed = np.zeros((size, size), bool)
    used = np.logical_or.reduce([m for m, _ in cover])
    solid = out_a[up // 2::up, up // 2::up, 3] >= 128
    for k, p in enumerate(parts):
        mask, pos = cover[k]
        ext, low = np.ptp(p["pos"], 0).max(), p["pos"].min(0)
        cell = lambda q: tuple(np.clip(((q - low) / ext * 508).astype(int) + 2, 0, 511)[:, 1:].T)
        side = np.zeros((512, 512), bool)
        side[cell(pos[mask & solid])] = True
        side = binary_dilation(binary_closing(side, iterations=2))
        tree = cKDTree(pos[mask]) if k else None
        for level in levels[1:]:
            m, at = uv_raster(level[k], size)
            m &= ~used
            if m.any():
                cut = ~side[cell(at[m])]
                if tree:
                    cut |= tree.query(at[m])[0] > EXPOSED * ext
                exposed[m] |= cut
    out_a[..., 3][grow(exposed)] = 0
    Image.fromarray(out_a, "RGBA").save(tmp / "a.png", compress_level=1)
    Image.fromarray(out_n, "RGB").save(tmp / "n.png", compress_level=1)
    return bc.albedo_chain(tmp / "a.png", True, ALBEDO), bc.normal_chain(tmp / "n.png", NORMAL), clash, int(exposed.sum())


# --- animation --------------------------------------------------------------------------------------------------

def skin(p, m):
    v = np.einsum("vk,tvkij->tvij", p["w"], m[:, p["jn"]])
    return np.einsum("tvij,vj->tvi", v[..., :3, :3], p["pos"]) + v[..., :3, 3]


def bake_animation(glb, parts):
    """Bone matrices (FRAMES, joints, 3, 4) from the parts' rescaled bind space to the normalised fish, and the
    interpolation error against the authored curves."""
    dense = np.arange(FRAMES * 2) / (FRAMES * 2) * glb.duration
    scales = [1 / np.ptp(p["pos"], 0).max() for p in parts]
    raw = [glb.globals_at(p["joints"], dense) @ p["ibm"] for p in parts]
    points = np.concatenate([skin(p, m[::10]) for p, m in zip(parts, raw)], 1)
    extent = np.ptp(points, 1).mean(0)
    # The pack's fish lie along Z with the head at -Z, or along X with the head at +X.
    turn = np.diag([-1., 1., -1.]) if extent[2] >= extent[0] else np.array([[0., 0, -1], [0, 1, 0], [1, 0, 0]])
    points = points @ turn.T
    lo, hi = points.min(1), points.max(1)
    length, centre = (hi - lo)[:, 2].mean(), ((lo + hi) / 2).mean(0)
    drift = np.abs(points.mean(1) - points.mean((0, 1))).max(0) / length
    fit = np.eye(4)
    fit[:3, :3], fit[:3, 3] = turn / length, -centre / length
    baked = np.concatenate([fit @ m @ np.diag([1 / s, 1 / s, 1 / s, 1]) for m, s in zip(raw, scales)], 1)
    # Some clips snap to the first pose in their last key (a fin of the queen angelfish jumps a quarter of its
    # length). Ease the mismatch in over the last half second instead.
    gap = baked[0] - (2 * baked[-1] - baked[-2])
    ramp = np.arange(1, LOOP_EASE + 1) / (LOOP_EASE + 1)
    baked[-LOOP_EASE:] += (ramp * ramp * (3 - 2 * ramp))[:, None, None, None] * gap
    half = baked[::2, :, :3].astype("<f2")
    base, verts = 0, []
    for p, s in zip(parts, scales):
        verts.append((p["pos"] * s, p["jn"] + base, p["w"]))
        base += len(p["joints"])
    lerped = (half + np.roll(half, -1, 0).astype(float)) / 2
    error = []
    for pos, jn, w in verts:
        q = dict(pos=pos, jn=jn, w=w)
        pad = np.concatenate([lerped, np.broadcast_to([0, 0, 0, 1.], lerped.shape[:2] + (1, 4))], 2)
        error.append(np.linalg.norm(skin(q, pad) - skin(q, baked[1::2]), axis=2))
    return half, scales, drift, np.concatenate(error, 1)


VERTEX = np.dtype([("pos", "<f4", 3), ("nor", "i1", 4), ("uv", "<u2", 2), ("joints", "u1", 4), ("weights", "u1", 4)])


def pack_vertices(p, scale, joint_base):
    used, idx = np.unique(p["idx"], return_inverse=True)
    v = np.zeros(len(used), VERTEX)
    v["pos"] = p["pos"][used] * scale
    v["nor"][:, :3] = np.round(p["nor"][used] * 127)
    v["uv"] = np.round(np.clip(p["uv"][used], 0, 1) * 65535)
    w = np.round(p["w"][used] * 255).astype(int)
    w[np.arange(len(w)), w.argmax(1)] += 255 - w.sum(1)
    v["weights"] = w
    v["joints"] = np.where(w > 0, p["jn"][used] + joint_base, 0)
    return v, idx.ravel()


def convert(job):
    root, fish = job
    glb = Glb(root)
    parts = glb.parts(fish)
    levels = build_lods(fish, parts)
    matrices, scales, drift, error = bake_animation(glb, parts)
    with tempfile.TemporaryDirectory() as tmp:
        albedo, normal, clash, exposed = build_textures(parts, levels, Path(tmp))
    meshes = []
    for level in levels:
        vs, ix, at, joint = [], [], 0, 0
        for p, source, s in zip(level, parts, scales):
            v, i = pack_vertices(p, s, joint)
            vs.append(v)
            ix.append(i + at)
            at += len(v)
            joint += len(source["joints"])
        meshes.append((np.concatenate(vs), np.concatenate(ix).astype("<u2")))
    encoded = [b"".join(bc.encode_level(l, f) for l in c) for c, f in ((albedo, "bc3"), (normal, "bc5"))]
    report = (f"{fish:2}: triangles {[len(i) // 3 for _, i in meshes]}, joints {matrices.shape[1]}, drift "
              f"{np.round(drift, 3).tolist()}, interpolation error max {error.max():.4f} p99.9 "
              f"{np.quantile(error, .999):.4f} mean {error.mean():.5f} (worst frame {error.max(1).argmax()}, {(error.max(1) > .02).sum()} over 2%), texture clash {clash:.3f}, cut texels {exposed}")
    return dict(meshes=meshes, matrices=matrices, encoded=encoded, top=albedo[0], report=report)


def write_pack(fish):
    """"RFS1", then u32: fish, lods, frames, vertices, indices, matrices. Per fish u32: joints, first matrix, then per
    LOD base vertex, first index, index count. Then the vertices (VERTEX, 28 bytes), the u16 indices (padded to 4
    bytes) and the matrices (3x4 half floats by row; frame * joints + joint within a fish)."""
    head, vs, ix, ms, nv, ni, nm = [], [], [], [], 0, 0, 0
    for f in fish:
        head += [f["matrices"].shape[1], nm]
        for v, i in f["meshes"]:
            head += [nv, ni, len(i)]
            vs.append(v)
            ix.append(i)
            nv += len(v)
            ni += len(i)
        ms.append(f["matrices"].reshape(-1, 12))
        nm += len(ms[-1])
    indices = np.concatenate(ix).tobytes()
    return (b"RFS1" + struct.pack("<6I", len(fish), LODS, FRAMES, nv, ni, nm) + struct.pack(f"<{len(head)}I", *head)
            + np.concatenate(vs).tobytes() + indices + b"\0" * (-len(indices) % 4) + np.concatenate(ms).tobytes())


def dds(size, layers, fmt, dxgi):
    # The coral writer builds the header; the levels were encoded in the workers.
    mips = [np.zeros((max(1, size >> k), max(1, size >> k), 4), np.uint8) for k in range(size.bit_length())]
    header = bytearray(bc.dds_array([mips[-1:]], fmt, dxgi)[:148])
    struct.pack_into("<II", header, 12, size, size)
    struct.pack_into("<I", header, 20, (size // 4) ** 2 * 16)
    struct.pack_into("<I", header, 28, len(mips))
    struct.pack_into("<I", header, 140, len(layers))
    return bytes(header) + b"".join(layers)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("pack")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--workers", type=int, default=8)
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with mp.Pool(args.workers) as pool:
        fish = []
        for f in pool.imap(convert, [(args.pack, i + 1) for i in range(FISH)]):
            print(f["report"], flush=True)
            fish.append(f)
    out = {"mesh": write_pack(fish), "albedo": dds(ALBEDO, [f["encoded"][0] for f in fish], "bc3", 78),
           "normal": dds(NORMAL, [f["encoded"][1] for f in fish], "bc5", 83)}
    np.save(args.out / "preview_albedo.npy", np.stack([f["top"] for f in fish]))
    pk4 = args.out / "reef-fish.pk4"
    with zipfile.ZipFile(pk4, "w") as z:
        for k, data in out.items():
            (args.out / Path(QPATHS[k]).name).write_bytes(data)
            z.writestr(zipfile.ZipInfo(QPATHS[k], (2026, 12, 23, 0, 0, 0)), data, zipfile.ZIP_DEFLATED, 6)
            print(f"{QPATHS[k]}: {len(data) / 1e6:.1f} MB")
    print(f"{pk4}: {pk4.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
