"""Convert DinurdoJK's pre-postprocess GPU samples and measure the particle draw."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

run, reference = map(Path, sys.argv[1:3])
start_ms = int(sys.argv[3])
ticks = (348, 374, 410, 492)


def sample(pattern):
    files = [p for p in run.glob(pattern) if p.stat().st_mtime_ns // 1000000 >= start_ms]
    if len(files) != 1:
        raise RuntimeError(f"Expected one fresh {pattern}, got {files}")
    return files[0]


def read(tick, which):
    file = sample(f"{tick}-{which}-*.raw")
    _, _, width, height, pitch, fmt = file.stem.split("-")
    dtype = {"Rgba16Float": "<f2", "Bgra8UnormSrgb": "u1", "Rgba8UnormSrgb": "u1",
             "Bgra8Unorm": "u1", "Rgba8Unorm": "u1"}[fmt]
    pixels = np.fromfile(file, dtype=dtype)
    pixels = pixels.reshape(int(height), int(pitch) // np.dtype(dtype).itemsize // 4, 4)
    pixels = pixels[:, :int(width)].astype(np.float32)
    if not np.isfinite(pixels).all():
        raise ValueError(f"Non-finite pixel in {file}")
    if which == "thickness":
        return pixels[..., 0]
    rgb = pixels[..., [2, 1, 0] if fmt.startswith("Bgra") else [0, 1, 2]]
    if dtype == "u1":
        rgb /= 255
    # The game sample is taken before the game's final postprocessing.
    if not fmt.endswith("Srgb"):
        rgb = np.clip(rgb, 0, 1)
        rgb = np.where(rgb < .0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - .055)
    return np.rint(rgb * 255).astype(np.uint8)


sheet = Image.new("RGB", (1024, 312 * len(ticks)), "#10181e")
draw = ImageDraw.Draw(sheet)
visible = 0
for row, tick in enumerate(ticks):
    stamp = f"{tick / 120:.2f}"
    browser = reference / f"render_t{stamp}.png"
    base = read(tick, "surface")
    color = read(tick, "composite")
    foam = read(tick, "thickness")
    counts = np.fromfile(sample(f"{tick}-rates.raw"), dtype="<u4")
    delta = np.abs(color.astype(np.int16) - base).max(axis=2)
    changed = int((delta >= 3).sum())
    visible += changed
    print(f"{stamp}s  births {counts[3:]}  foam pixels {int((foam > .05).sum())}"
          f"  particle draw changed {changed} pixels by >= 3/255")
    y = row * 312
    draw.text((8, y + 6), f"Shorebreak   /   live site   /   {stamp} s" if browser.exists()
              else f"Costadelsol   /   before particles   /   {stamp} s")
    draw.text((520, y + 6), "DinurdoJK   /   Costadelsol   /   ocean pass")
    left = Image.open(browser) if browser.exists() else Image.fromarray(base)
    right = Image.fromarray(color)
    right.save(run / f"game_t{stamp}.png")
    sheet.paste(left.resize((512, 288), Image.Resampling.LANCZOS), (0, y + 24))
    sheet.paste(right.resize((512, 288), Image.Resampling.LANCZOS), (512, y + 24))
sheet.save(run / "comparison.png")
if not visible:
    raise RuntimeError("The whitewater draw made no visible contribution")
