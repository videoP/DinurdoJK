# Fitted breaklines · focused comparison

JS 7 partitions whole rows and columns. JS 12 constrains a triangulation with simplified contour segments, including oblique ones, then fits vertex heights by least squares with shared border unknowns. Repeated ribs can retain an axial grid. Short, poorly supported contours use the RMS-driven adaptive triangulator. If a contour fit's RMS exceeds the larger of four byte levels and 35% of the requested tolerance, JS 12 also tries the adaptive fit and keeps the smaller RMS. That extra work matters for preprocessing cost.

## Measurements

CPU only, one JS job at a time, one Rayon thread for field preparation. The existing lab adapter decoded game textures, extracted height or integrated XY with the client solver. Both meshers got identical bytes. JS 7 and JS 12 used tolerance 0.16 and the same ceiling per row. Figures use the two-phase evaluator at texel centers. Height RMS is percent of the full displacement range. Diagonal recall is percent of qualifying reference edge samples. See [metric definitions](../README.md#reading-results).

| Input | Height source | JS 7 → 12 triangles | RMS % | Diagonal recall % | Edge precision % |
|---|---|---:|---:|---:|---:|
| desert/crate2_lid | NH alpha | 242 → 166 | 6.27 → 3.48 | 39.8 → 85.7 | 71.4 → 96.4 |
| bounty/hexfloor | NH alpha | 240 → 252 | 2.84 → 2.04 | 9.5 → 72.2 | 84.1 → 97.4 |
| desert/crate2_lid | NH integrated XY | 242 → 254 | 11.37 → 9.51 | 36.5 → 42.3 | 70.6 → 65.4 |
| bounty/hexfloor | NH integrated XY | 240 → 254 | 6.04 → 5.61 | 12.1 → 29.7 | 82.4 → 71.1 |
| bounty/new_hexfloor | N integrated XY | 240 → 254 | 4.08 → 3.33 | 6.8 → 18.5 | 78.0 → 56.4 |
| desert/t_rockwall1 | N integrated XY | 252 → 254 | 7.91 → 6.81 | 3.1 → 9.3 | 47.2 → 51.9 |
| quicktrip/qt_wall_insets | Rend2 | 64 → 64 | 4.89 → 4.94 | 0 → 0 | 99.8 → 91.7 |
| Beveled octagonal panel | Analytic control | 60 → 34 | 8.46 → 1.25 | 31.1 → 100 | 41.5 → 100 |

The first six rows used 128×128 samples and a ceiling of 256. The wall used 256×256 and a ceiling of 64. The control used 128×128 and a ceiling of 64. For the control take absolute texel-center distances x and y from the tile center, set d = max(x − 47, y − 40, (x + y − 65) / √2), then round 48 + 160 × clamp(−d / 5, 0, 1) to bytes. All eight JS 12 outputs passed the static evaluator's geometry checks with zero measured border mismatch.

## Interpretation

- Packed height gave the most convincing geometric results. The crate used 31% fewer triangles with lower height error and less invented relief on flat regions. Flat tilt fell from 2.50° to 0.59°. The hex floor used 12 more triangles.
- On both forced XY cases, the initial contour-only fit lost important shapes. The residual check switched both to adaptive triangulation. RMS improved over JS 7 but precision fell. More local edges were recovered alongside more unsupported ones. The same tradeoff occurred on the normal-only floor.
- The wall's axial profile retained its triangle count. Height RMS worsened by 0.05 percentage points. The raw source contains texture variation that generates many diagonal gradient samples, even where the intended structure is vertical.
- The four XY rows measure fidelity to the solver output. They cannot establish that integration itself recovered the authored shape. The next useful comparison is the location and polarity of edges in NH alpha versus integrated XY before triangulation.
- This small development set informed the decisions above. It is not an independent validation set. No GPU time, game FPS or reliable preprocessing speed comparison was measured. Keep the candidate in the lab pending broader evidence.

The [CLI examples](../README.md#small-comparisons-without-a-browser) reproduce the paired cases. For the last two normal-only inputs pass `--source n` and their material names. The wall measurement used the native Rend2 path, which can differ slightly from the browser's JPEG decoder and downsampler.
