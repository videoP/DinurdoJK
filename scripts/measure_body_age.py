"""Print the bind-pose scale ratios used by body_shape/procedural.rs.

python scripts/measure_body_age.py <CharMorph-Vitruvian folder>
CC0, Sean Buckley and Olaf Delgado-Friedrichs
https://github.com/Upliner/CharMorph-Vitruvian/tree/c252d1fc7f00ba59d87b66b3d32fa3471fc6ee44

Age_Baby is a dense displacement from the shared base. Measure the resulting
body in its own joint frames so that different bind poses keep their angles.
"""
from pathlib import Path
import sys
import numpy as np


def sparse(data):
    start = 0
    for name, count in zip(data["names"].tobytes().split(b"\0"), data["cnt"].astype(int)):
        end = start + count
        yield name.decode(), data["idx"][start:end], data["weights"][start:end]
        start = end


def measure(v, joints, skin):
    at = {name.removeprefix("joint_"): np.average(v[i], axis=0, weights=w)
          for name, i, w in joints}
    shoulder, elbow, wrist = (at[f"{part}_l_head"] for part in ("upperarm", "lowerarm", "hand"))
    hip, knee, ankle = (at[f"{part}_l_head"] for part in ("thigh", "calf", "foot"))
    neck = (at["neck_01_tail"] + at["spine_05_tail"]) / 2

    def section(prefix, a, b):
        # Median radius near mid-shaft. Exclude blended joints and other limbs.
        weights = np.zeros(len(v))
        for name, i, w in skin:
            if name.startswith(prefix):
                weights[i] += w
        offset = v[weights > .5] - a
        axis = b - a
        t = (offset @ axis) / (axis @ axis)
        radial = offset - t[:, None] * axis
        return np.median(np.linalg.norm(radial[(t > .3) & (t < .7)], axis=1))

    trunk = v[(v[:, 2] > hip[2]) & (v[:, 2] < neck[2]) & (np.abs(v[:, 0]) < hip[0])]
    return dict(
        leg=hip[2] - v[:, 2].min(), torso=neck[2] - hip[2], head=v[:, 2].max() - neck[2],
        arm=np.linalg.norm(elbow - shoulder) + np.linalg.norm(wrist - elbow),
        hip=hip[0] - at["thigh_r_head"][0], shoulder=shoulder[0] - at["upperarm_r_head"][0],
        depth=np.ptp(trunk[:, 1]),
        arm_radius=section("upperarm_l", shoulder, elbow) + section("lowerarm_l", elbow, wrist),
        leg_radius=section("thigh_l", hip, knee) + section("calf_l", knee, ankle),
    )


def main(load):
    base = load("morphs/L1/Default.npy")
    young = base + load("morphs/L2/Age_Baby.npy")
    joints = list(sparse(load("joints/mannequin.npz")))
    skin = list(sparse(load("weights/mannequin.npz")))
    rest, target = (measure(v, joints, skin) for v in (base, young))
    for name in rest:
        ratio = target[name] / rest[name]
        assert 0 < ratio < 1, name
        print(f"{name} = {ratio:.4f}")


if __name__ == "__main__":
    main(lambda path: np.load(Path(sys.argv[1]) / path))
