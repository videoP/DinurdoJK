#!/usr/bin/env python3
"""Convert the "Speargun ( with Arms )" model by frkndgr (CC BY 4.0) into game assets, without the arms.

    python import_speargun.py "Development Docs/spear" speargun.pk4
    python scripts/pk4_merge.py assets/dinurdo-assets.pk4 speargun.pk4

Geometry and animation come from the GLB. The textures come from the FBX zip: the GLB lost most of its smoothness maps.

speargun.md3       one frame. The surfaces prefixed gun_, slide_ and spear_ each have their own origin. SCALE times
                   larger than life, because MD3 stores positions in 1/64 unit.
speargun_hand.md3  no surfaces; the 16 s take at 30 frames per second, in JKA units with the eye at the origin:
                   tag_weapon in the view, tag_slide and tag_spear in the gun.
"""
import io, json, math, struct, sys, zipfile
import numpy as np
from PIL import Image

UNITS = 1.25            # JKA units per source unit: the forearm of the removed arms becomes 26 cm long
SCALE = 8.0             # of the static MD3
EYE = (3.15, 7.8, -0.5) # the eye in the source scene (left, up, forward)
FPS, FRAMES = 30, 481
ROOT = "models/japro/spearfishing/"
GUN, SPEAR, SLIDE = 45, 46, 48   # nodes
# surface name, material, nodes
SURFACES = [("gun_body", "gun_body", (51, 54)), ("gun_grip", "gun_grip", (53,)), ("gun_trim", "gun_trim", (55,)),
            ("gun_frame", "gun_frame", (56,)), ("slide_band", "band", (49,)), ("spear_shaft", "shaft", (47,))]
TEXTURES = [("gun_body", 1, 2048), ("gun_grip", 2, 512), ("gun_frame", 4, 512), ("gun_trim", 5, 64)]
# Untextured in the source: linear colour, metalness, roughness.
FLAT = [("shaft", 0.36367, 0.51657, 0.63238), ("band", 0.64356, 0.44343, 0.78725)]
LOCAL = np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1.0]])   # gun space (muzzle -y, up z) to JKA (x forward, y left, z up)
WORLD = np.array([[0, 0, 1], [1, 0, 0], [0, 1.0, 0]])    # scene space (forward z, up y) to JKA


class Glb:
    TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
    WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

    def __init__(self, data):
        size = struct.unpack_from("<I", data, 12)[0]
        self.j, self.bin = json.loads(data[20:20 + size]), data[28 + size:]
        self.nodes = self.j["nodes"]
        self.parent = {c: i for i, n in enumerate(self.nodes) for c in n.get("children", [])}
        self.tracks = {}
        for c in self.j["animations"][0]["channels"]:
            s = self.j["animations"][0]["samplers"][c["sampler"]]
            self.tracks[c["target"]["node"], c["target"]["path"]] = (
                self.read(s["input"])[:, 0].astype(float), self.read(s["output"]).astype(float))

    def read(self, index):
        a = self.j["accessors"][index]
        v, n, t = self.j["bufferViews"][a["bufferView"]], self.WIDTH[a["type"]], np.dtype(self.TYPES[a["componentType"]])
        return np.ndarray((a["count"], n), t, self.bin, v.get("byteOffset", 0) + a.get("byteOffset", 0),
                          (v.get("byteStride", t.itemsize * n), t.itemsize)).copy()

    def value(self, node, path, time, default):
        track = self.tracks.get((node, path))
        if track is None:
            return np.array(self.nodes[node].get(path, default), float)
        times, values = track
        i = int(np.clip(np.searchsorted(times, time, "right") - 1, 0, len(times) - 2))
        f = np.clip((time - times[i]) / (times[i + 1] - times[i]), 0.0, 1.0)
        a, b = values[i], values[i + 1]
        return a * (1 - f) + (-b if path == "rotation" and a @ b < 0 else b) * f

    def matrix(self, node, time, stop=None):
        """Transform of `node` in `stop` (or the scene)."""
        out = np.eye(4)
        while node is not None and node != stop:
            m = np.eye(4)
            if "matrix" in self.nodes[node]:
                m = np.array(self.nodes[node]["matrix"], float).reshape(4, 4).T
            else:
                x, y, z, w = (lambda q: q / np.linalg.norm(q))(self.value(node, "rotation", time, (0, 0, 0, 1)))
                m[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                                      [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                                      [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
                m[:3, :3] *= self.value(node, "scale", time, (1, 1, 1))
                m[:3, 3] = self.value(node, "translation", time, (0, 0, 0))
            out, node = m @ out, self.parent.get(node)
        return out


def tag(name, basis, origin):
    """`basis` columns are the images of forward, left and up."""
    axes = (basis / np.linalg.norm(basis, axis=0)).T
    return struct.pack("<64s12f", name.encode(), *origin, *axes.ravel())


def frame(lo, hi):
    return struct.pack("<10f16s", *lo, *hi, 0, 0, 0, float(max(np.linalg.norm(lo), np.linalg.norm(hi))), b"import")


def md3(name, frames, tags, surfaces):
    count = len(tags) // max(len(frames), 1)
    at_tags = 108 + 56 * len(frames)
    at_surfaces = at_tags + 112 * len(tags)
    body = b"".join(surfaces)
    head = struct.pack("<4si64s9i", b"IDP3", 15, name.encode(), 0, len(frames), count, len(surfaces), 0,
                       108, at_tags, at_surfaces, at_surfaces + len(body))
    return head + b"".join(frames) + b"".join(tags) + body


def surface(name, shader, position, normal, uv, triangles):
    xyz = np.round(position * SCALE * 64).astype(int)
    assert np.abs(xyz).max() < 32768, name
    turn = 255 / math.tau
    vertices = b"".join(struct.pack("<3hH", *p, (round(math.atan2(n[1], n[0]) * turn) % 255) << 8
                                    | round(math.acos(max(-1.0, min(1.0, n[2]))) * turn))
                        for p, n in zip(xyz.tolist(), normal.tolist()))
    # MD3 triangles are clockwise.
    index = triangles[:, [0, 2, 1]].astype("<i4").tobytes()
    at_shader = 108 + len(index)
    at_uv = at_shader + 68
    at_xyz = at_uv + 8 * len(xyz)
    return struct.pack("<4s64s10i", b"IDP3", name.encode(), 0, 1, 1, len(xyz), len(triangles), 108, at_shader, at_uv,
                       at_xyz, at_xyz + len(vertices)) + index + struct.pack("<64si", (ROOT + shader).encode(), 0) \
        + uv.astype("<f4").tobytes() + vertices


def build(folder):
    glb = Glb(open(folder + "/speargun__with_arms.glb", "rb").read())
    surfaces, corners = [], []
    for name, material, nodes in SURFACES:
        part = {"gun": GUN, "slide": SLIDE, "spear": SPEAR}[name.split("_")[0]]
        # The slide's own scale is baked into its vertices; its tag stays a pure rotation.
        scale = np.linalg.norm(glb.matrix(part, 0.0, glb.parent[part])[:3, :3], axis=0) if part != GUN else np.ones(3)
        chunks, base = [], 0
        for node in nodes:
            p = glb.j["meshes"][glb.nodes[node]["mesh"]]["primitives"][0]
            m = np.diag([*scale, 1.0]) @ glb.matrix(node, 0.0, part)
            position = (glb.read(p["attributes"]["POSITION"]) @ m[:3, :3].T + m[:3, 3]) @ LOCAL.T * UNITS
            normal = glb.read(p["attributes"]["NORMAL"]) @ np.linalg.inv(m[:3, :3]) @ LOCAL.T
            normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
            # The GLB's images are stored upside down compared with those of the FBX.
            uv = glb.read(p["attributes"]["TEXCOORD_0"]) * (1, -1) + (0, 1)
            chunks.append((position, normal, uv,
                           glb.read(p["indices"])[:, 0].astype(int).reshape(-1, 3) + base))
            base += len(position)
        position, normal, uv, triangles = (np.concatenate(c) for c in zip(*chunks))
        corners.append(position * SCALE)
        surfaces.append(surface(name, material, position, normal, uv, triangles))
        print(f"{name}: {len(position)} vertices, {len(triangles)} triangles")
    everything = np.concatenate(corners)
    files = {"speargun.md3": md3(ROOT + "speargun.md3", [frame(everything.min(0), everything.max(0))], [], surfaces)}

    tags = []
    for i in range(FRAMES):
        gun = glb.matrix(GUN, i / FPS)
        tags.append(tag("tag_weapon", WORLD @ gun[:3, :3] @ LOCAL.T, WORLD @ (gun[:3, 3] - EYE) * UNITS))
        for name, node in (("tag_slide", SLIDE), ("tag_spear", SPEAR)):
            m = glb.matrix(node, i / FPS, GUN)
            tags.append(tag(name, LOCAL @ m[:3, :3] @ LOCAL.T, LOCAL @ m[:3, 3] * UNITS))
    files["speargun_hand.md3"] = md3(ROOT + "speargun_hand.md3", [frame((-1,) * 3, (1,) * 3)] * FRAMES, tags, [])

    def encode(image, **options):
        out = io.BytesIO()
        image.save(out, **options)
        return out.getvalue()

    with zipfile.ZipFile(folder + "/speargun-with-arms.zip") as z:
        for name, number, size in TEXTURES:
            def load(kind):
                image = Image.open(io.BytesIO(z.read(f"textures/zipkin1_MAT_SpearGun_{number}_{kind}.png")))
                bands = [b.resize((size, size), Image.Resampling.BOX) for b in image.split()]
                return np.stack([np.asarray(b) for b in bands], -1)
            colour, normal, gloss = load("AlbedoTransparency"), load("Normal"), load("MetallicSmoothness")
            rmo = np.stack([255 - gloss[..., 3], gloss[..., 0], np.full((size, size), 255, np.uint8)], -1)
            files[name + ".jpg"] = encode(Image.fromarray(colour[..., :3]), format="JPEG", quality=93, subsampling=0)
            files[name + "_n.png"] = encode(Image.fromarray(normal[..., :3]), format="PNG", optimize=True)
            files[name + "_rmo.png"] = encode(Image.fromarray(rmo), format="PNG", optimize=True)
    for name, linear, metal, rough in FLAT:
        grey = round(255 * (1.055 * linear ** (1 / 2.4) - 0.055))
        for suffix, pixel in (("", (grey,) * 3), ("_n", (128, 128, 255)), ("_rmo", (round(rough * 255), round(metal * 255), 255))):
            files[f"{name}{suffix}.png"] = encode(Image.new("RGB", (4, 4), pixel), format="PNG")
    with zipfile.ZipFile(folder + "/speargun__with_arms.zip") as z:
        files["license.txt"] = z.read("license.txt") + b"\n\nModified for DinurdoJK: arms removed, converted to MD3.\n"
    return files


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    with zipfile.ZipFile(sys.argv[2], "w", zipfile.ZIP_DEFLATED) as out:
        for path, data in build(sys.argv[1]).items():
            out.writestr(ROOT + path, data)
            print(f"{path}: {len(data)} bytes")
