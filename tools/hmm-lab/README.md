# HMM Lab

Open [static version/index.html](<static version/index.html>) directly or double-click **Start Lab.cmd**. The same two-phase page works from disk, a static host or the optional Python server. Browser mode runs all thirteen JavaScript meshers without a server.

## Choosing a texture

The **Starter set** has 18 thumbnails across all eight categories. Try the crate lid and ribbed wall for straight edges, the two hex floors for diagonals, and rock or sand for irregular relief. Use the flat controls to check for unwanted bumps. **Show grid** expands the strip. **All materials** opens the original 75 textures, including five flat controls. Both phases share your selection.

The static page includes authored references for 16 starters. **NH** means a normal with packed height and **N** means a normal alone. Turn on **With authored normals** to compare generators against those references. You can still generate normals and mesh any of the 75 textures. Loading the local PBR packs through **Open files** brings the total to 42 matched materials in this collection.

## 01 ? Texture ? normal

The lab opens with **desert/crate2_lid**. Its 512?512 diffuse and 1024?1024 authored NH companion are embedded, along with the Quicktrip wall diffuse. The crate reference matches the local PBR entry byte for byte. The wall has no matching reference in these packs.

**Authored reference** shows the real normal, independent of the generator. The closest badge identifies the smallest mean angular error among displayed candidates. Both maps are reduced to a common grid of up to 256 samples per axis by averaging XY in each source bin. Z is rebuilt from XY, with out-of-disk directions normalized. The comparison averages angles in degrees across the tile. It ignores alpha, stored blue and display lighting. Flat areas can dominate the average. Look at edges under shared light as well. **Use in phase 2** carries the selected pixels over, including packed height.

**Open files** supports the following local inputs.

- Optionally select **JKA_HMM_Corpus** to read a local copy of the collection. The included gallery works without a folder prompt.
- Select the PBR PK3 files together from `C:\Games\JK Assets\JKA\base`. The page indexes their directories and reads individual companion entries on demand. Standard stored and deflated ZIP entries are supported. No packs are uploaded or extracted to disk. A reload resets the selections.
- **Attach reference** pairs a file with the current diffuse. Name packed maps with the `_nh` suffix. When both N and NH are available use the reference selector to switch between them.

To refresh the offline gallery after changing the corpus or PBR packs, run `python -B tools/hmm-lab/prepare-offline.py` from the repository root with the original packs available. It generates `catalog.js` and about 53 MiB of browser-readable image data in `static version/offline/`. Keep that folder with the page. The browser loads the packaged data on demand.

The [browser generators](<static version/maps.js>) follow the wrapping base-level recipes below. The optional native backend uses Rust. Browser JPEG decoding, resampling of irregular dimensions and floating-point arithmetic can differ between backends.

| Generator | Implementation and scope |
| --- | --- |
| Rend2 | `r_genNormalMaps 1`. Shares [the client's height generator](../../crates/jka-client-core/src/materials/generated_height.rs). [maps.rs](maps.rs) ports the wrapping base-level Sobel and packing from `materials.rs::rend2_normal`. The reference is TaystJK/OpenJK Rend2 `RGBAtoNormal`. |
| VisionJK | `r_genNormalMaps 2`. Calls [the client's generator and strength lookup](../../crates/jka-client-core/src/materials/vision_normal.rs) directly. The port identifies VisionJK `tr_matgen.cpp` and `tr_automat.cpp` at c32fbee37. The lab passes the texture path as the shader name and assumes a repeating surface. It has no shader stages or surface-light declarations. |
| DirectXTex | Under **More generators**. Rust port of [Microsoft ComputeNMap](https://github.com/microsoft/DirectXTex/blob/main/DirectXTex/DirectXTexNormalMaps.cpp) for luminance, wrapped edges, amplitude 1, no occlusion and 8-bit output. |
| Three.js r71 | Under **More generators**. Rust port of [ImageUtils.getNormalMap](https://github.com/mrdoob/three.js/blob/r71/src/extras/ImageUtils.js) with default depth 1, clamped red-channel input and the original eight-face average and blue encoding. Check tile edges carefully. |

These are specific recipes. The ports have not been byte-compared with upstream binaries. See [licenses](vendor/normal-generators.txt). Relighting rebuilds Z from XY as the client integration path does. A diffuse image can contain paint, shadows and highlights that have no corresponding displacement. The PBR companion is a visual reference, not a guaranteed solution.

### Optional native backend

For client modes 0?5, automatic PK3 access or the Node command, run `python tools/hmm-lab/serve.py` from the repository root. It serves the same page at [127.0.0.1:8765](http://127.0.0.1:8765/). The adapter uses rustc and existing `target/fast` game dependencies. If missing, populate them via `.\build.ps1 -Fast -Output C:\Games\JK`. Use `--no-browser` for command-line work or `--assets` for another base folder.

At startup the server matches the exact texture stem against `_nh` and `_n` entries in local `*pbr*.pk3` archives. It looks in explicit asset folders first, then repository `base`, then `C:\Games\JK Assets\JKA\base`. Within a folder the last pack by name wins. The app reads each match on demand without extracting a second corpus. Restart after changing packs.

The local scan found 26 NH and 18 N maps across 42 materials. Two materials have both. **With authored normals** filters to available matches. **Open files** accepts a local diffuse, normal, normal-height or red height image, up to 32 MiB and 4096 pixels per axis. A new upload replaces the previous local input.

## 02 · Normal → mesh

**Fitted panels · 64** restores the wall, original JS diffuse decoding and Rend2 preparation, 256-pixel field, 0.16 tolerance and the saved 64-triangle allowance. A runs **JS 7 · Orthogonal fitted panels** and B runs **JS 12 · Fitted breaklines**. To reproduce the other saved wall settings, select JS 2 or JS 9 and set the limit to 256. The old results recorded 186 triangles for straight strips and 126 for coherent contours. The static page's adaptive run tried several allowances and selected a different one for each method.

JS 12 fits local contours along bevel shoulders so a diagonal or clipped corner need not split every grid row. It fits height at texel centers. It uses axial profiles for strongly directional fields and adaptive triangulation when straight features lack support. A large residual triggers a second fit. See the [small comparison and limitations](measurements/README.md).

The **Original static lab** group uses all twelve methods directly from the static page's worker source. The JS numbers are independent of client mode numbers. **Original JS · diffuse** is available under Rend2 for the old decoder and downsampler. For other inputs the same JS meshers can work on the client's prepared field.

The HMM modes in [the client](../../crates/jka-client-core/src/scene/hmm/algorithm.rs) turn a height field into geometry. The lab prepares that field **once** per comparison and feeds identical bytes to both modes.

- Packed alpha is the default for NH, Rend2 and VisionJK. N uses the client's [periodic XY integration](../../crates/jka-client-core/src/scene/hmm/normal.rs). Choose **Integrate XY** on NH to see what gets lost without its authored height. An unusable normal raises an error instead of silently switching inputs.
- [Game height selection](../../crates/jka-client-core/src/scene/hmm.rs) prefers authored height, optionally integrates authored normals in mode 2 with `r_hmmHeightFromNormal`, then uses Rend2 generated height when permitted. VisionJK displacement and integration of generated normals are lab experiments.
- Use **0 · Periodic Delaunay** as the common baseline. Compare **2 · Straight bevels** for repeated straight features and **4 · Regularized shapes** for panels and outlines. Modes 1, 3 and 5 remain selectable for projected simplification, feature contours and primitive priors. Check the reported route because a structural method can fall back.
- **Reconstructed height** shows the final triangles sampled back onto the input grid, with a common grayscale range. Click any of the three height images to enlarge it. Missing samples appear yellow.
- Compare a panel, a rough surface and a flat control separately. For example, use `danger/panels_ext`, `desert/t_rockwall1` and `cairn/basicltgray`. Categories help sampling. They never force a mesher. Material names can affect VisionJK strength.
- Start at 256 pixels, tolerance 0.16 and a source limit of 2048. These are lab defaults. The limit is a ceiling for refinement. A method can finish sooner. Projection can add triangles, and mode 1 can remove them. Compare the **final** counts.
- Rotate either linked view, toggle wireframe, inspect from above and drag the cross-section slider through corners and bevels. Display gain affects only the view. **Try fewer triangles** also runs a looser tolerance and two lower ceilings. Click a method in the results table to display that trial on its side. Use this to compare costs at visually acceptable quality. Export JSON records both the displayed pair and the trials.

### Reading results

[Shape metrics](<static version/shape-metrics.js>) compare the same texel grid for every method. A periodic 3×3 binomial filter and central differences locate gradient maxima. The threshold is 6% of the input's 1st–99th percentile height span, with a floor of two byte levels. A match must lie in a 3×3 neighborhood, point in the same direction within 22.5°, and retain at least 40% of the queried gradient magnitude.

- **Edge recall** is the fraction of input edge samples matched in the reconstruction. **Diagonal recall** restricts the input to orientations more than 22.5° from either axis.
- **Edge precision** checks the other direction. It flags unsupported ridges even when recall is high. Matches are local and can share a neighbor.
- **Flat tilt** averages the angle due to excess gradient magnitude where every input gradient in the 3×3 neighborhood is at most one byte per texel. The angle uses the preview relief scale.
- Inspect sample counts in JSON. A missing population gives no measurement. Noise can register as an edge, especially on rock. A diagonal sample is evidence of a local slope direction and cannot prove a whole line stayed straight.

The static benchmark includes these dimensions in Pareto comparisons when available across a matched group. The historical score and adaptive stop rule stay unchanged. Saved 1.1 runs have no shape metrics. Run a fresh comparison for those columns.

[compare.js](<static version/compare.js>) samples the clipped, simplified tile at the prepared texel centers. RMS and peak errors are fractions of the full height range. Mean slope error is the mean angle between reference and reconstructed height normals using forward differences with wrapping, at preview displacement scale. Uncovered samples, conflicting heights or degenerate faces suppress these errors. This check does not prove topology or catch every sub-texel artifact. Inspect silhouettes, flat areas, corner placement and unwanted diagonal ridges directly.

Native build time covers preparation from the supplied field through projection and simplification. JS timing covers the original mesher call. Both exclude normal generation, integration, process or worker launch, transfer, evaluation and drawing. Compare timings within one backend. Single-tile counts cannot establish in-game FPS. BSP boundaries, repetition, visibility, material cost and streaming all matter.

**Retiring a method** requires consistent evidence across representative inputs of the same class. Look for an alternative that preserves the same important shapes with fewer final triangles and no recurring loss of detail, seam quality or build cost. Keep specialized wins visible even if the overall average is poor. Record actual fallback paths. Do not count identical outputs as independent wins.

### Small comparisons without a browser

With the server running, Node 20+ can print one JSON line per material and mode using the same field and measurement code as the page.

```powershell
node tools/hmm-lab/inspect.mjs
node tools/hmm-lab/inspect.mjs --modes js7,js12 --size 128 --budget 256 desert/crate2_lid bounty/hexfloor
node tools/hmm-lab/inspect.mjs --modes js7,js12 --xy --size 128 --budget 256 desert/crate2_lid bounty/hexfloor
node tools/hmm-lab/inspect.mjs --source nh --xy --modes 0,2,4 desert/crate2_lid
node tools/hmm-lab/inspect.mjs --source vision --budget 1024 --tolerance 0.12 --size 256 danger/panels_ext desert/t_rockwall1
```

The first command compares modes 0 and 4 on a crate and a rock wall. The default source is authored NH, then N if NH is absent. Missing authored input is reported. Explicit sources are `n`, `nh`, `rend2`, `vision`, `directx` and `three`. Use `--xy` to bypass packed height.

## Why the old leaderboard is archived

The [saved JavaScript results](<static version/benchmark-results.json>) contain 900 adaptive comparisons on 75 materials and 216 fixed comparisons on just `doomgiver/metalpanel1gd` and `bounty/hexfloor`. All 1,116 used Rend2 height. With timing excluded, the adaptive metric records for modes 3 and 4 matched on 75 of 75 materials, 5 matched 3 on 72, and 2 matched 0 on 66. Matching metrics alone cannot establish identical geometry or performance on authored maps. The old weighted score also mixes pass thresholds, triangle savings and fit to a filtered target.

Use **Benchmark** in the page footer for the original batch workflow. **View fitted panels ? 64** opens the saved wall settings. **Wall comparison** prepares JS 2, 7, 9 and 12 for an adaptive run. On disk, select **Load JKA corpus (75)** and choose the **static version** folder for the original benchmark and saved results. Browser file permissions do not carry across navigation. Keep the static folder together when copying or hosting the lab.
