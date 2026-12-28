"""Bake customization/body/shapes.bin and its sibling face.bin.

usage: python scripts/bake_body_shapes.py <CharMorph-Vitruvian folder> <CharMorph-Antonia folder> <out.bin> [Age_Baby.npy]
The final argument is only needed for a partial Vitruvian checkout missing the dense age morph.

Sources (credit both, see customization/body/LICENSE.txt):
  Antonia Polygon, Olaf Delgado-Friedrichs and contributors, CC-BY 3.0
    https://github.com/Upliner/CharMorph-Antonia      breast, female glutes, thighs, old age, face
  Vitruvian, Sean Buckley and Olaf Delgado-Friedrichs, CC0
    https://github.com/Upliner/CharMorph-Vitruvian    fat, muscle, waist, hips, male glutes, young age, frame and limbs
The round belly is shaped here (`round_belly`).

Layout, little endian, metres, +x left, -y front, +z up. Read by
crates/jka-assets/src/body_shape/shapes.rs.
  "JKSHAPE4"
  two bodies (female, male):
    14 segments (SEGMENTS order) of start xyz, end xyz
    u32 count, then per point: xyz, 3 weights, COLUMNS displacements as i16 xyz
      in units of 0.01 mm, 3 u8 segments + 0
  four patches (female breast size, female breast shape, female glute, male glute):
    landmark xyz, half width, 4 slider values
    u32 count, then per point: xyz, 4 displacements
face.bin: "JKFACE01" then 89 rows x 41 columns of 8 i16 xyz offsets in body units.
"""
import struct, sys
from pathlib import Path
import numpy as np

VIT, ANT, OUT = map(Path, sys.argv[1:4])
SEGMENTS = ["torso", "head"] + [f"{p}_{s}" for s in "lr" for p in ("arm", "fore", "hand", "thigh", "calf", "foot")]

COLUMNS = ["fat", "thin", "muscle", "belly 1/3", "belly 2/3", "belly", "waist narrow", "waist wide",
           "hips narrow", "hips wide", "thighs thin", "thighs thick", "old", "young",
           "shoulders", "ribcage", "arms", "hands", "calves", "feet"]
STEP = 1e-5

smooth = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
names = lambda d: [n.decode() for n in d["names"].tobytes().split(b"\0")]


def find(root, *options):
    return next(root / o for o in options if (root / o).exists())


ref = np.load(find(VIT, "morphs/L1/Default.npy", "Default.npy")).astype(float)


def slider(name):
    d = np.load(find(VIT, f"morphs/L2/{name}.npz", f"L2/{name}.npz")); out = np.zeros_like(ref); out[d["idx"]] = d["delta"]
    return out


def sparse(path):
    d = np.load(path); out, at = {}, 0
    for n, k in zip(names(d), d["cnt"].astype(int)):
        out[n] = d["idx"][at:at + k].astype(int), d["weights"][at:at + k].astype(float); at += k
    return out


def owner(n):
    s = n[-2:] if n[-2:] in ("_l", "_r") else ""
    for prefix, part in (("neck", "head"), ("head", "head")):
        if n.startswith(prefix): return part
    for prefix, part in (("upperarm", "arm"), ("lowerarm", "fore"), ("thigh", "thigh"), ("calf", "calf"), ("foot", "foot"), ("ball", "foot")):
        if n.startswith(prefix): return part + s
    return "hand" + s if s and not n.startswith("clavicle") else "torso"


joints = sparse(find(VIT, "joints/mannequin.npz", "rig/joints.npz"))
skin = np.zeros((len(ref), len(SEGMENTS)))
for n, (i, w) in sparse(find(VIT, "weights/mannequin.npz", "rig/weights.npz")).items(): skin[i, SEGMENTS.index(owner(n))] += w
skin /= np.maximum(skin.sum(1, keepdims=True), 1e-9)
torso = skin[:, 0]


ant = np.load(find(ANT, "morphs/L1/Default.npy", "Default.npy")).astype(float)
if (ANT / "L2.npz").exists():                       # packed form, layout per CharMorph lib/morphs.py
    d = np.load(ANT / "L2.npz"); pack = {}; at = full = 0
    for n, k in zip(names(d), d["cnt"].astype(int)):
        if k >= 0: pack[n] = d["idx"][at:at + k], d["delta"][at:at + k]; at += k
        else: pack[n] = np.arange(len(ant)), d["full"][full]; full += 1
else:
    pack = {f.stem: (lambda d: (d["idx"], d["delta"]))(np.load(f)) for f in (ANT / "morphs/L2").glob("*.npz")}


def mix(**k):
    out = np.zeros_like(ant)
    for n, w in k.items(): i, e = pack[n.replace("_", " ")]; out[i] += w * e
    return out


# Antonia and the female Vitruvian body are the same mesh shape apart from the arms.
from scipy.spatial import cKDTree
_far, _twin = cKDTree(ant).query(ref + slider("Gender_Female"))


def antonia(**k):
    """An Antonia mix on Vitruvian's points, which both sexes share."""
    out = np.zeros_like(ref); same = _far < .004; out[same] = mix(**k)[_twin[same]]; return out


def round_belly(v, s):
    """A round belly grown out of the trunk, s 0..1: an egg around the abdomen that
    the skin is pushed out to, fuller below and with a longer slope above."""
    centre = np.array([0, .03, 1.03 + .005 * s]); radii = np.array([.125 + .035 * s, .115 + .135 * s, .135 + .06 * s])
    off = v - centre; length = np.linalg.norm(off, axis=1); ray = off / np.maximum(length, 1e-6)[:, None]
    stretch = np.ones((len(v), 3)); stretch[:, 2] = np.where(ray[:, 2] < 0, .86, 1.12)
    egg = 1 / np.sqrt(((ray / (radii * stretch)) ** 2).sum(1))
    soft = .03; x = (egg - length) / soft; rest = soft * np.log1p(np.exp(-3.5))
    grow = np.where(x > 30, egg - length, soft * np.log1p(np.exp(np.clip(x, -40, 30))) - rest)
    grow = np.maximum(np.where(x < -3.5, 0, grow), 0)
    grow *= smooth(.05, -.02, off[:, 1]) * smooth(.24, .19, np.abs(v[:, 0])) * smooth(.80, .86, v[:, 2]) * smooth(1.32, 1.25, v[:, 2])
    return ray * grow[:, None]


def thin_out(points, columns, cell):
    """One averaged point per cell: plenty for low-poly game bodies, and it calms fine detail."""
    _, ids = np.unique(np.floor(points / cell).astype(int), axis=0, return_inverse=True); ids = ids.ravel()
    n = np.bincount(ids)[:, None]
    def mean(v):
        out = np.zeros((len(n), v.shape[1])); np.add.at(out, ids, v); return out / n
    return mean(points), [mean(c) for c in columns]


def segments(v, scale=1.0):
    def at(n):
        i, w = joints[f"joint_{n}"]; return (v[i] * w[:, None]).sum(0) / w.sum()
    hips = (at("thigh_l_head") + at("thigh_r_head")) / 2; neck = (at("neck_01_tail") + at("spine_05_tail")) / 2

    def middle(z):
        near = v[(np.abs(v[:, 2] - z) < .015 * scale) & (np.abs(v[:, 0]) < .05 * scale)]
        return (near[:, 1].min() + near[:, 1].max()) / 2

    # JKA's spine joints sit midway between belly and back, the donor's near the back.
    seg = {"torso": (np.array([0, middle(hips[2]), hips[2]]), np.array([0, middle(hips[2] + .25 * scale), neck[2]])),
           "head": (at("neck_02_tail"), at("head_tail"))}
    for s in "lr":
        for part, bone, end in (("arm", "upperarm", f"lowerarm_{s}_head"), ("fore", "lowerarm", f"hand_{s}_head"), ("hand", "hand", f"hand_{s}_tail"),
                                ("thigh", "thigh", f"calf_{s}_head"), ("calf", "calf", f"foot_{s}_head"), ("foot", "foot", f"foot_{s}_tail")):
            seg[f"{part}_{s}"] = at(f"{bone}_{s}_head"), at(end)
    return seg


# Age_Baby is relative to the shared base, before either adult gender morph.
age_file = Path(sys.argv[4]) if len(sys.argv) > 4 else find(VIT, "morphs/L2/Age_Baby.npy", "L2/Age_Baby.npy")
age = np.load(age_file)
if age.shape != ref.shape or not np.isfinite(age).all():
    raise ValueError("Age_Baby does not match the Vitruvian base")
young = ref + age
young_seg = segments(young, .2936)


def young_residual(v, seg):
    """Bring the endpoint back into each adult bind frame before subtracting.

    procedural.rs already scales lengths, breadth and radii (measure_body_age.py).
    Undo those changes here so the new column only supplies the remaining contour.
    """
    out = np.zeros_like(v)
    for k, name in enumerate(SEGMENTS):
        mask = skin[:, k] > 0
        a, b = seg[name]
        u, w = young_seg[name]
        offset = young[mask] - u
        if name == "torso":
            shoulder_z = (young_seg["arm_l"][0][2] + young_seg["arm_r"][0][2]) / 2
            t = np.clip(offset[:, 2] / (shoulder_z - u[2]), 0, 1)
            offset[:, 0] /= .3251 + (.2438 - .3251) * t
            offset[:, 1] /= .4018
            offset[:, 2] *= (b[2] - a[2]) / (w[2] - u[2])
        elif name == "head":
            offset /= .3843
        else:
            # Keep joint centres fixed. Rotate the radial offset between the
            # two bind directions, including at elbows and knees.
            axis = w - u
            t = (offset @ axis) / (axis @ axis)
            radial = offset - t[:, None] * axis
            src, dst = axis / np.linalg.norm(axis), (b - a) / np.linalg.norm(b - a)
            turn = np.cross(src, dst)
            first = np.cross(turn, radial)
            rotated = radial + first + np.cross(turn, first) / (1 + src @ dst)
            radius = .3742 if name.startswith(("arm", "fore", "hand")) else .3221
            if name.startswith("foot"):
                radius = .2454
            offset = t[:, None] * (b - a) + rotated / radius
        out[mask] += (a + offset - v[mask]) * skin[mask, k, None]
    return out


def extremity(v, part, name, scale):
    """Keep the authored surface change after removing translation and scale.

    The mannequin joint is a weighted point on the donor. Fit a uniform scale
    about it on both sides. procedural.rs applies the same scale to the game
    mesh and pivots, with the wrist or sole fixed instead of the donor offset.
    """
    delta = slider(name)
    residual = np.zeros_like(v)
    for side in "lr":
        key = f"{part}_{side}"
        i, w = joints[f"joint_{key}_head"]
        x = v - np.average(v[i], axis=0, weights=w)
        y = delta - np.average(delta[i], axis=0, weights=w)
        weight = skin[:, SEGMENTS.index(key)]
        m = weight > .5
        fit = (x[m] * y[m]).sum() / (x[m] * x[m]).sum()
        if abs(fit - scale) > .002:
            raise ValueError(f"{name} joint scale changed to {fit}, update procedural.rs")
        local = y - scale * x
        if part == "foot":
            # Keep the shoe sole at its authored height.
            local[:, 2] *= smooth(.01, .06, v[:, 2])
        residual += local * weight[:, None]
    return residual


def body(gender):
    v = ref + slider(gender)
    seg = segments(v)
    hips, neck = seg["torso"]

    def lean(delta):
        """Shift shared by belly and back at each height: posture, not size."""
        zs = np.linspace(hips[2] - .08, v[:, 2].max() - .02, 60); out = []
        for z in zs:
            s = (torso + skin[:, 1] > .5) & (np.abs(v[:, 2] - z) < .02) & (np.abs(v[:, 0]) < .07); y = v[s, 1]
            out.append((delta[s][y < y.min() + .015, 1].mean() + delta[s][y > y.max() - .015, 1].mean()) / 2)
        return np.interp(v[:, 2], zs, np.convolve(np.pad(out, 3, "edge"), np.ones(7) / 7, "valid"))

    centre = v[:, 1] - hips[1]; up = v[:, 2] - hips[2]; trunk = np.maximum(torso, skin[:, 1])
    # Muscle: thickness only, and the stomach stays flat.
    muscle = slider("BodyType_Muscular"); muscle[:, 1] -= lean(muscle) * trunk
    belly = smooth(0, -.06, centre) * smooth(-.12, 0, up) * smooth(.34, .24, up) * np.maximum(torso, smooth(.09, .03, np.abs(v[:, 0])))
    muscle[:, 1] = np.where(muscle[:, 1] < 0, muscle[:, 1] * (1 - .85 * belly), muscle[:, 1])
    # Fat: the donor fattens the upper back but not the waist behind the belt, which
    # sets the chest behind the hips. Even out the back, and keep neck and head in place.
    fat = slider("BodyType_Fat")
    back = smooth(0, .06, centre) * torso * smooth(.05, .16, up)
    fat[:, 1] = np.where(fat[:, 1] > 0, fat[:, 1] * (1 - .62 * back), fat[:, 1])
    fat[:, 1] -= lean(fat) * trunk * smooth(neck[2] - hips[2] - .09, neck[2] - hips[2], up)
    thin = slider("BodyType_Emaciated")
    waist, hip = slider("Waist_Width"), slider("Waist_Hips_Width")
    # The younger donor also stands differently. Remove the common shift of
    # the front and back of the torso, keeping the head in its own joint frame.
    youth = young_residual(v, seg)
    youth[:, 1] -= lean(youth) * torso
    columns = [fat, thin, muscle, round_belly(v, .2), round_belly(v, .6), round_belly(v, 1.),
               -1.7 * waist + antonia(Waist_wasp=.5), 2.3 * waist, -1.4 * hip, 1.9 * hip,
               antonia(Thigh_full=-1., Thigh_wide=-.5, Thigh_inner_contour=.6),
               antonia(Thigh_full=1.5, Thigh_wide=.6, Thigh_inner_contour=-.6, Calf_full=.5),
               antonia(Old_body_only=.5, Old_head_only=.6) + .3 * thin, youth,
               slider("Shoulders_ShoulderWidth"), slider("Torso_RibWidth"),
               slider("Arms_BicepSize") + slider("Arms_TricepSize") + slider("Arms_Forearm_Girth"),
               extremity(v, "hand", "Hands_Size", .168), slider("Legs_Calves_Size"),
               extremity(v, "foot", "Legs_FeetSize", .283)]
    pts, (w, *moves) = thin_out(v, [skin, *columns], .010)
    top = np.argsort(-w, axis=1)[:, :3]; tw = np.take_along_axis(w, top, 1); tw /= tw.sum(1, keepdims=True)
    raw = b"".join(struct.pack("<6f", *a, *b) for a, b in (seg[k] for k in SEGMENTS)) + struct.pack("<I", len(pts))
    rows = np.zeros(len(pts), dtype=[("f", "<f4", 6), ("d", "<i2", 3 * len(COLUMNS)), ("s", "u1", 4)])
    rows["f"] = np.concatenate([pts, tw], 1); rows["s"][:, :3] = top
    moves = np.round(np.concatenate(moves, 1) / STEP); assert np.abs(moves).max() < 32767; rows["d"] = moves
    print(gender, "points", len(pts)); return raw + rows.tobytes(), v


def patch(points, deltas, values, landmark, half):
    """Moved points plus a still rim, so neighbouring parts stay put."""
    moved = np.max([np.abs(d).max(1) for d in deltas], axis=0) > 1e-5
    keep = cKDTree(points[moved]).query(points, distance_upper_bound=.05)[0] < .05
    keep &= np.linalg.norm(points, axis=1) > 0
    p, d = points[keep], [x[keep] for x in deltas]
    print("patch points", len(p), "moving", int(moved.sum()), "landmark", landmark.round(3), "half width", round(float(half), 3))
    return struct.pack("<8fI", *landmark, half, *values, len(p)) + np.concatenate([p, *d], 1).astype("<f4").tobytes()


def apex(v, z0, z1, sign):
    s = (v[:, 0] > .02) & (v[:, 0] < .16) & (v[:, 2] > z0) & (v[:, 2] < z1); return v[s][(v[s][:, 1] * sign).argmax()]


def hip_width(v, z): return np.abs(v[(np.abs(v[:, 2] - z) < .03) & (np.abs(v[:, 0]) < .24), 0]).max()


def face_grid():
    """Antonia's front surface in 2 mm increments, mirrored at the midline.

    Project along depth so eyelids and eyeballs, or teeth and lips, sample
    the same movement. Keep the outer contour ahead of the mouth interior.
    The lip seam is at z=1564 mm and eye centres at (+/-33, 1634) mm.
    """
    moves = np.stack([
        mix(Nose_even_bigger=.65, Nose_small=-.45),
        mix(Nose_wide=.8),
        mix(Mouth_big=.9),
        mix(Lips_full_top=1.6, Lips_full_bottom=1.2),
        mix(Eyes_big=1.3),
        mix(Eyes_move_outside=1.1),
        mix(Chin_wide=.9),
        mix(Cheek_bones_1=.55, Cheek_bones_2=.55, Cheek_bones_gone=-.35),
    ], axis=1)
    x, y, z = ant.T * 1000
    z = z - 1564
    keep = (np.abs(x) < 85) & (z > -65) & (z < 121) & (y < -10)
    xy = np.column_stack((np.abs(x[keep]), z[keep]))
    delta = moves[keep]
    delta[:, :, 0] *= np.sign(x[keep, None])
    # Cull buried points in each small neighbourhood before interpolation.
    depth = y[keep]
    near = cKDTree(xy).query_ball_point(xy, 2.5)
    front = depth <= np.array([depth[i].min() for i in near]) + 3
    u, v = np.meshgrid(np.arange(0, 81, 2), np.arange(-60, 117, 2))
    dist, ids = cKDTree(xy[front]).query(np.stack([u, v], axis=-1), k=6)
    weights = 1 / (dist ** 2 + 1.5)
    weights /= weights.sum(axis=2, keepdims=True)
    field = (delta[front][ids] * weights[..., None, None]).sum(axis=2)
    field *= (smooth(12, 4, dist[:, :, 0]) * smooth(80, 68, u)
              * smooth(-60, -43, v) * smooth(116, 95, v))[..., None, None]
    field[:, 0, :, 0] = 0
    raw = np.rint(field / STEP)
    assert raw.shape == (89, 41, 8, 3) and np.abs(raw).max() < 32767
    assert np.all(np.abs(raw).max(axis=(0, 1, 3)) > 0)
    return raw.astype("<i2").tobytes()


blob = b"JKSHAPE4"; shapes = {}
for g in ("Gender_Female", "Gender_Male"): raw, shapes[g] = body(g); blob += raw
size = mix(Breast_big=1.); z = ant[size[:, 1].argmin(), 2]
blob += patch(ant, [mix(Breast_big=-.35, Breast_flat=.6), mix(Breast_big=.2, Breast_implant=.3), mix(Breast_big=.4, Breast_implant=.6, Breast_diameter=.2),
                    mix(Breast_big=.6, Breast_implant=.9, Breast_diameter=.4)], (-2, .75, 1.5, 3), apex(ant, z - .09, z + .09, -1), 0)
lift = mix(Breast_turn_up=1., Breast_lower_move_up=.8, Breast_implant=.35, Breast_droop=-.25)
blob += patch(ant, [mix(Breast_droop=1., Breast_upper_move_down=1.1), lift / 3, lift * 2 / 3, lift], (-1, 1 / 3, 2 / 3, 1), apex(ant, z - .09, z + .09, -1), 0)
s = apex(ant, .8, 1.02, 1)
blob += patch(ant, [mix(Glute_scale_Z=-.6), mix(Glute_scale_Z=.5, Glute_shape_1=.2), mix(Glute_scale_Z=.95, Glute_shape_1=.35),
                    mix(Glute_scale_Z=1.4, Glute_shape_1=.5)], (-2, 1.25, 2.5, 4), s, hip_width(ant, s[2]))
male = shapes["Gender_Male"]; s = apex(male, .8, 1.02, 1); g = slider("Waist_GluteSize")
blob += patch(male, [g * k for k in (-.7, .65, 1.25, 2.)], (-2, 1.25, 2.5, 4), s, hip_width(male, s[2]))
face = b"JKFACE01" + face_grid()
OUT.parent.mkdir(parents=True, exist_ok=True)
for path, payload in [(OUT, blob), (OUT.with_name("face.bin"), face)]:
    path.write_bytes(payload)
    print("wrote", path, len(payload), "bytes")
