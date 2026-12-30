# Coral reef

Client-only coral decoration on submerged seabed. One slider, `r_reef` (Setup > Video > Ocean > "Coral reef", archived, 0..10, default 0, tick at 1):

- `0` is off: no candidate generation, no GPU allocation, no reef draw.
- `1` is the regular density.
- `5` is as dense as the reef was before the slider existed (4 trials per square metre). Placement rate is `density / 5`.

The reef is prepared at map load when `r_reef` is above 0. Enabling it on a map loaded without it builds it on a low-priority worker from the cached prepared map (`LiveReef` in `renderer/world/reef.rs`), GPU objects included, with a row in the progress HUD; every change applies live. Cells are generated at the next rate step above the wanted density (`GENERATION_RATES` in `renderer/world/reef.rs`) and each colony carries a random threshold, so the slider thins and thickens the reef without regenerating until it crosses a step.

Console-only filters: `r_reefMinDepth`, `r_reefMaxDepth`, `r_reefMaxSlope`, `r_reefMaterialFilter` and `r_reefMaterialSand/Rock/Gravel/Dirt/Mud/Other` (JKA surface material flags of the seabed). The effective minimum depth is `r_reefMinDepth + r_blueWaterHeight / 0.78` (the McCowan breaking depth), so corals stay out of the surf zone and move deeper as the swell grows.

None of the limits is a hard line. Over a band inside each one (the first 3 m deeper than the minimum depth, the last 6 m shallower than the maximum depth, 12 degrees under the slope limit, the last 40% of the draw range) the density ramps from full to none, colonies leaving in their `r_reef` threshold order. Each colony's world-fixed patch noise (about 14 m lobes) moves where in the band its ramp starts, so the edge is irregular instead of following a depth contour or a ring around the eye. Colonies in the depth/slope bands also grow smaller (55% at the outer end). The habitat zone that picks the species is chosen from the depth jittered by up to 1.5 m, so the species mix blends across zone boundaries. Constants: `RANGE_BAND`, `SHALLOW_BAND`, `DEEP_BAND`, `SLOPE_BAND`, `EDGE_JITTER`, `MARGIN_SCALE`, `ZONE_BLEND` in `renderer/world/reef.rs`.

## Assets

The corals are authored GLB models (`Development Docs/Patch20/Corals.zip` and `Corals 2.zip`: 72 shapes, three LODs each). `import_corals.py` converts them offline into `dinurdo-corals.pk4`, merged into `dinurdo-assets.pk4` with `python scripts/pk4_merge.py assets/dinurdo-assets.pk4 dinurdo-corals.pk4` (`models/reef/corals.bin` plus three BC texture-set arrays: albedo, normal, material) and writes `corals_species.rs` (the compiled-in table: shapes, scales, habitat weights per depth zone, mesh ids from 0). Usage:

    python import_corals.py <pack 1 dir> <pack 2 dir> --out <dir> --albedo 2048 --normal 1024 --material 1024

Needs numpy, scipy, Pillow and `pip install meshoptimizer`. Put the pk4 in both `assets/` and the runtime `shared` folder. A missing or malformed pack disables the reef with a log line.

The impostor atlases are not shipped. On the first map with a reef, a worker thread (`renderer/world/reef_impostor.rs`, baker in `impostor.rs`) rasterizes each variant's LOD0 on the CPU, one layer per variant: albedo with coverage in alpha (BC3 sRGB 512x512, 4 mips) and object-space normal with view depth (BC3 256x256, 3 mips). Each variant is cached under `DinurdoJK/cache/impostors/coral-*.imp`, keyed by the pack's content. Until the bake is done the corals keep their last mesh.

Only authored data is used: albedo, normal, roughness and emissive maps from the packs; shells carry authored metallic in the albedo alpha of opaque sets. Emissive and the coral glow replay (the JKA authored-glow pass) are gated by `r_pbr`, like BSP emissive companions.

## Rendering

`shader_modules/slang/effects/reef_generated.slang` is the source, edited by hand (its WGSL original is retired; do not run `generate_reef.py`). The Tidewater underwater receiver (caustics, attenuation, dive lamps) is shared with BSP materials, models and fish. Surface 24 is opaque coral, surface 25 is alpha-masked and two-sided.

The corals stand still, so `reef_tw::stillLight` finds what the water above does to their light per vertex (the light maps, the refraction, the attenuation) and `reef_tw::stillDirect` only reads the caustic textures per pixel. Keep both equal to `hookDirectModulation` / `hookAmbientModulation`. Cutouts are discarded before the lighting. Cells are walked nearest first and the meshes drawn in that order, so near corals hide far ones before those are lit. A colony's habitat share is stored and found again only when a depth or slope limit changes.

The corals are lit from the sun's direction under water (`under_water` in `renderer/world/reef.rs`), the one their shadows fall along. Upstream shades with the direction above water. The beam is weakened by its spread, so a level coral top gets the same sunlight as the seabed.

## Shadows

Under Tidewater water the corals shade the seabed, models, fish, each other and the light shafts (`r_reefShadows`, on by default; "Coral and rock shadows" on the Ocean page). Upstream draws its large hard corals into its sun cascades; here every coral, soft cut-outs included, goes into one map along the refracted sun (`ocean/tidewater/fish_shadow.rs`, 2048 texels over 64 m, about 22 MB with mips, made on first use). The corals stand still, so the map is a cached picture: `ReefMap::prepare_shadow` lays it out again only when the eye has moved 5 m, the sun, the water plane or a reef setting changed, or cells near the eye were generated. The map stores the highest coral along each ray, drawn as its coarsest mesh; a coral that lies under another within the same ray casts nothing of its own. Lakes and Hybrid water have no receivers of their own: there `renderer/life_shadows.rs` lays the same map, with each coral as strong as the sun is where it stands, over the scene together with the fish's.

Ambient light: each coral samples the map's light grid once where it stands, through the function the players use (`CoralLight`, `sample_entity_base_light`: relit color space, weather tint and Ponlai map grade included), and again only when the grid or a tint changes. It travels in `Instance::ambient` and is multiplied in per vertex. In the shader it takes `lifeShade` like the direct light, because the seabed's shadow dims its whole lightmap, ambient included. Without a light grid it is a flat 0.5 (`NO_GRID_AMBIENT`).

## LOD

Coral obeys `r_lodscale` and `r_lodbias` (`RenderCommand::SetBspModelLod`). Per shape `lod = [a, b, unused]` in radii: the LOD 0/1 and 1/2 switch distances scale with `r_lodscale / 5` (5 is the engine default, so default behaviour keeps the original distances) and `r_lodbias` is added to the chosen LOD. The LOD settings never change which corals draw or how far: they only choose mesh, LOD mesh or impostor inside the range.

Past `IMPOSTOR_LOD` (40 radii of air distance, scaled by `r_lodscale`; the murky-water LOD extra and `r_lodbias` do not move it) a coral is drawn as an octahedral impostor for the rest of the range: one instanced quad per coral, all in a single draw (`vs_impostor` / `fs_impostor` in `reef.wgsl`, a port of [boimp](https://github.com/robtfm/boimp)'s hemispherical grid: 8x8 views, three blended per pixel with depth-corrected coordinates). Variants whose last mesh has fewer than 32 triangles (the small cut-out cards) keep the mesh. The impostor is lit with the reef's `lit()` and the Tidewater receiver like the meshes, from the baked albedo and normal; it has no specular or emissive (the meshes' `r_pbr` terms), so it adds no glow.

## Placement per growth form

Each shape's growth form (see `FORMS` in the importer) inherits Tidewater's placement for the stock species it stands in for: habitat weights per depth zone, tilt toward the seabed normal (`align`), burial (`sink`) and vertical / horizontal stretch ranges, averaged over those species (`STOCK_PLACEMENT`). E.g. massive heads tilt about 0.6 and sink 4-5%, branching corals tilt 0.15-0.5, rods and cards barely tilt. Size ranges are per-form target radii. The slope limit stays the global `r_reefMaxSlope`; there were never per-species slope limits.

## Origin

Placement, habitat weights and the underwater receiver come from the Tidewater reef adapter (see LICENSE-Tidewater.txt). The original procedural species, the GLSL Studies staghorn and kelp ports and their bakes were removed on 2026-12-18.

`r_reefDistance` (metres, default 0) sets the coral draw distance. At 0 it follows the water clarity: a coral draws while the water part of the sight line is shorter than the underwater medium's cull distance (`OceanSettings::underwater_cull_distance_for_medium`, capped at 400 m), and within 110 m of air above water. Every coral also stops at 400 radii of air distance (`SIZE_CULL_RADII`, under about two pixels), whether or not it has an impostor or the bake has finished. While the range ramp passes its threshold a coral fades out (`FADE_BAND`): soft cards and impostors dither (`fadedOut` in `reef.wgsl`, instance `stretch_flex.w`), hard meshes shrink so `fs_hard` keeps early depth. Cells are generated out to the same range. Each generated 8 m cell keeps a box around its colonies and their distinct PVS clusters, so a cell outside the view frustum or the eye cluster's PVS is rejected before its colonies are walked (a single-cluster cell skips the per-colony PVS test). `MAX_VISIBLE` (65536) is a safety cap, not the range: past it the reef thins evenly over the whole range (the corals with the lowest density thresholds stay, the value `r_reef` thins by) instead of stopping in a disc around the eye. The log line `[REEF] corals visible: N of M in range` shows when it binds.

`r_impostorSkipLods` 1 (2 adds misc_model_static MD3s) takes a coral that has an impostor straight from LOD0 to the impostor. LOD1 and LOD2 are not authored: `import_corals.py` makes them with meshoptimizer `simplifyWithAttributes`, open borders locked (plate, fan and card outlines stay put), light normal/UV weights (0.1) so the error is geometric, and error bounds of 0.8% (LOD1) and 2.5% (LOD2) of the shape's extent. A level that saves under 10% of the triangles reuses the previous mesh. Each shape's switch distances come from the error meshoptimizer reports: a level is used from where that error is under one pixel at 1080 lines and a 90 degree FOV (`LOD_PIXEL`), about 7 and 22 radii for most shapes (so LOD2 only shows briefly before the impostor at 40). Overall LOD1/LOD2 keep 65% / 26% of the triangles.

## Sandy seabed

`r_seabed` (0..3, default 1, 0 off) works without the reef, under the Hybrid and Tidewater oceans. It is ported from Tidewater too and has no asset files.

- The bed (`shader_modules/slang/bsp/djk_shared/seabed.slang`) replaces the color and normal of the map's own ground before lighting, through the weather ground's shading, so the triangle draws once and keeps its lightmap, caustics and shadows. `scene/seabed.rs` flags the shaders with loose ground (sand, gravel, dirt, mud, grass or leaves by the `q3map_material` compiled into the BSP; untagged shaders and rock keep their texture) under an ocean, a body of touching water brushes at least 40 m wide.
- `renderer/lighting/seabed.rs` makes the still water level per spot from the map's water brushes and Tidewater's detail texture. Tidewater bakes its seagrass and rubble masks from its island; here the same formulas run on that texture's noise.
- Rocks, pebbles and shell grit (`renderer/world/seabed_rocks.rs`) sit on the ground the shader paints: `Ground::at` repeats its masks, so change both together. They need the ocean's surface overhead, not water contents at the bed: some maps' water brushes stop above it (costadelsol). No stone stands higher than half a metre, because none has collision. The rocks join the corals' shadow map.
