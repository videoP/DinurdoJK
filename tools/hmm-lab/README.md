# HMM Lab

## Standalone JavaScript experiments

Open [standalone.html](standalone.html) directly or upload that one file to any static host. The renderer, Web Worker, and exact `qt_wall_insets.jpg` and `crate2_lid_nh.tga` inputs are embedded. PNG, JPEG, WebP, and TGA uploads stay in the browser.

Use the same controls to compare adaptive triangle refinement, an axis-aligned grid, and strips fitted along recurring features. The JavaScript experiments use their own meshers, so their triangle counts can differ from the game. To iterate in the repo, edit `browser-mesher.js`, run `python tools/hmm-lab/bundle-standalone.py`, and reload the page. You can also edit the worker script directly inside the standalone HTML.

Use `python tools/hmm-lab/bundle-standalone.py --assets "C:\path\to\JKA\base"` to refresh the embedded textures from another local install.

## Rust renderer preview

From the repository root, run:

```powershell
python tools/hmm-lab/serve.py
```

The launcher opens `http://127.0.0.1:8765/`. The lab uses Python, `rustc`, and the game dependencies in the existing `target/fast` cache. If that cache is missing, populate it with the normal `build.ps1 -Fast`. Three.js r169 and OrbitControls are included under their MIT license. Image data stays on localhost.

- Drop a PNG, JPEG, or TGA into the input area, or select a preset. The game presets read from the local JKA packs. Use `--assets "C:\path\to\JKA\base"` to point at another installation.
- Use **Red / grayscale** for heightmaps, **Alpha** for authored `_nh` textures, and **Rend2 from diffuse** for `r_hmm 2` when the engine generates height from the base image.
- Switch between algorithms **0–5** with the camera held in place. The defaults of `0.16` height error and `8192` source triangles match `r_hmmQuality 0`, `r_hmmMaxTris 32768`, and `r_hmmGlobalThreshold 1`.
- Modes **3–5** are the Rust ports of the structural reconstruction experiments. Feature-aligned contours use a periodic filtered heightfield. Regularized shapes fit supporting lines where the contours support them. Primitive prior favors repeated profiles and simpler bevels. The status line reports the model the mesher accepted.
- The optional bilateral filter operates on the prepared height samples and wraps at the edges. Toggle **Height texture** to see those samples on the mesh.
- Use **Rebuild mesh** after editing Rust. The server recompiles the small adapter when the shared code changes. There is no game build or map reload in this loop.

The output uses the renderer’s source meshing, tile clipping, and simplification on a flat preview plane. BSP surface boundaries, map lighting, and streaming are outside the preview. Source residual measures the worst sample error reported against the mesher’s input, after any filtering.
