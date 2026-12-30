# Marine wildlife and fishing

Use **Setup > Video > Ocean > Fish** or set `r_marineFish 1` to enable ambient wildlife. Density ranges from 0 to 4. Schools need suitable BSP water with a valid bed and work with stock JKA, Hybrid, Lakes and Tidewater. Fishing can load a hooked model independently.

Under Tidewater water the animals shade the bed, models, corals, each other and the light shafts (`r_marineFishShadows`, on by default). In other water `renderer/life_shadows.rs` lays the same shadow map, with the corals', over the scene below them, as strong as the sun is there. Rivers have no fish, and hooked fish cast no shadow.

## Fishing previews

Use `fishing test N` with a number from 1 to 60 while idle or viewing a landed fish. The preview uses the midpoint weight and sets no record. The reef yellow boxfish is #21 and the pelagic ocean sunfish is #24.

The first 23 catches use the reef pack and the next 37 use the pelagic pack. The final 21 models are ambient animals. Sizes and encounter rates are gameplay estimates. The length columns in wildlife.csv describe free-swimming animals. The weight columns describe catches. Whale sharks swim at 6 to 10 m in open water and the catch table uses a juvenile size range.

## Wildlife audio

Enhanced water sounds uses the 16-second bubble recording for the underwater loop with a half-second fade. Swimming increases its level. Underwater ambience controls the loop and animal calls. Water movement controls the extra bubble level while swimming and the wildlife movement effects.

With Fish enabled, nearby animals can be heard in any direction. Movement comes from speed, fleeing, proximity to the surface and encounters between whales and squid. The Dana octopus squid uses the supplied vampire squid spray as a shared escape effect. The long calls and groups play as varied excerpts of up to 15 seconds with faded edges. The short recordings use the normal effects cache. The sound bank in `marine_audio.rs` records the integrated loudness of the packaged Ogg files in LUFS.

## Asset layout

The reef importer `import_reef_fish.py` exports 23 models. Run the wildlife importer from the repository root with the extracted assets and its Python dependencies available.

```
python crates/jka-client-core/src/renderer/marine_fish/import_wildlife.py artifacts/beyond-blue/animals artifacts/beyond-blue/wildlife.pk4
python scripts/pk4_merge.py assets/dinurdo-assets.pk4 artifacts/beyond-blue/wildlife.pk4
```

Update the adjacent SHA-256 file and sync the merged pack to the game's `DinurdoJK/shared` folder. The binary archives are ignored by Git. Keep `wildlife.csv`, the renderer model IDs, the catch table and the approach names in sync. The importer expects the extracted primary GLBs, the free-swimming boga mesh, material metadata, textures and WAVs. The 39 separate habitat-review groups are outside this wildlife pack.

The pelagic and fauna WLF1 files contain four LODs, packed vertices and per-clip half-float 3 by 4 skin matrices. The importer resamples locomotion at 24 Hz, keeps each clip's duration and removes root travel for path following. Rigid school meshes receive weighted swim loops offline. The runtime selects a swim cycle by seed and fades through that cycle when changing direction or sprinting. Eight-frame steering ramps supply poses for turns and vertical movement. Their neutral references are excluded from the swim cycles. Fishing uses the primary loop with extra fight and flap bends. Cinematic interactions and Unity controller logic remain in the extraction.

Each group has BC3 sRGB color, BC5 normal and linear BC3 emission arrays with mip chains. Jelly coverage uses a screen-door approximation. The school shader pulses emissive areas and the fishing model path adds a separate emissive pass for luminous catches. Calls use short positional clips from nearby visible animals while the listener is underwater. The pack also contains longer recordings that are not played as incidental calls.

The loader stages one group at a time. Buffers remain resident while density is off. Habitat tiles are rebuilt when the map source or server seed changes. A tile budgets up to 35 groups per tier, scales down for small pools, and checks water clearance before placement. Giant animals have a separate clearance rule and a limit of one per tile per tier. Fish follow the coral swell rule: they need `r_blueWaterHeight / 0.78` more water under them and swim at least that far below the still surface, so higher swell moves them deeper and a change of wave height rebuilds the habitat tiles. `r_showtris 1024` shows fish wireframes.

## Shared schools

Schools follow deterministic paths seeded by map and server. Fish within a species' `flee` distance of a visible player are pushed off their path for a few seconds and then return to it. That part is computed locally and can differ a little between clients. Free-fly spectators do not scare fish.

Dana octopus squid, octopuses and seven-arm octopuses release ink as they bolt from a player. The submerged cloud renderer uses the alpha channel of the 8 by 8 animation in `Effects/Ink/FX_Smoke_D.png`, packed as `textures/fish/ink.png`. Ink works independently of blood and sound settings. Each cloud lasts 4.5 seconds, with up to four at once.

A fishing line can call a fish away (`FishClaim`/`FishPick`). The bite is decided by the fishing code alone; the renderer only picks the nearest suitable visible fish and leaves it out of its school while the claim lasts. If there is none, the fishing code brings a fish up from the deep.
