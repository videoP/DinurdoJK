//! Environment.
use crate::scene::{
    Bsp, SurfaceKind, Vec3, WeatherOcclusionBrush, WeatherOcclusionSide, WeatherOcclusionSource,
    WeatherOcclusionTriangle,
};

/// Whether rain can pool on a surface with these shader contents/flags.
/// `MATERIAL_*` ids come from JKA `surfaceflags.h` (see `jka_assets::bsp`).
pub(in crate::scene) fn surface_holds_puddles(contents: u32, surface_flags: u32) -> bool {
    const CONTENTS_LAVA: u32 = 0x0000_0002;
    const CONTENTS_WATER: u32 = 0x0000_0004;
    const ABSORBENT_MATERIALS: [u32; 13] = [
        5,  // short grass
        6,  // long grass
        8,  // sand
        9,  // gravel
        13, // water
        14, // snow
        15, // ice
        16, // flesh
        19, // dry leaves
        20, // green leaves
        21, // fabric
        22, // canvas
        27, // carpet
    ];
    if contents & (CONTENTS_LAVA | CONTENTS_WATER) != 0 {
        return false;
    }
    let material = surface_flags & jka_assets::bsp::MATERIAL_MASK;
    !ABSORBENT_MATERIALS.contains(&material)
}

/// Height at and above which nothing counts as rain cover, for maps that paint
/// their sky onto solid geometry instead of a `surfaceparm sky` shader.
///
/// mp/ctf4, hoth3, duel2/3/10 and t3_stamp carry no sky surface at all: the lid
/// over the city is an ordinary caulk brush showing `textures/mp/h_black_100` on
/// its underside, so every outdoor column reads as roofed and rain never reaches
/// the street. On those maps the hull lid is treated as sky; room ceilings below
/// it keep blocking, so interiors stay dry. Maps with a real sky are untouched -
/// their sky brushes are already excluded and a high ceiling there is a ceiling.
fn skyless_shell_floor(bsp: &Bsp, world: &jka_assets::bsp::Model) -> f32 {
    const SURF_SKY: u32 = 0x0000_2000;
    // ctf4's lid is stepped (tops at 2560 and 2688), so the band has to be deeper
    // than one lid thickness while staying far above any authored roof.
    const SHELL_BAND: f32 = 512.0;
    let has_sky = bsp
        .shaders
        .iter()
        .any(|shader| shader.surface_flags & SURF_SKY != 0);
    if has_sky || !world.maxs[2].is_finite() {
        return f32::INFINITY;
    }
    world.maxs[2] - SHELL_BAND
}

pub(in crate::scene) fn bsp_weather_occlusion_source(
    bsp: &Bsp,
    mesh: &jka_assets::bsp::Mesh,
    materials: &[crate::materials::SurfaceMaterial],
) -> Option<WeatherOcclusionSource> {
    const CONTENTS_SOLID: u32 = 0x0000_0001;
    const CONTENTS_TERRAIN: u32 = 0x0000_1000;
    // q3map2 marks everything that does not seal the world (clip volumes, nodraw
    // solids, triggers) translucent. Paired with "no drawn side" that is exactly
    // the invisible-but-solid set, which must not cast a rain shadow.
    const CONTENTS_TRANSLUCENT: u32 = 0x8000_0000;
    const SURF_SKY: u32 = 0x0000_2000;
    const SURF_NODRAW: u32 = 0x0020_0000;
    let world = bsp.models.first()?;
    let cover_ceiling = skyless_shell_floor(bsp, world);
    let mut brushes = Vec::new();
    let mut water_volumes = Vec::new();
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for brush_index in world.brushes.clone() {
        let Some(brush) = bsp.brushes.get(brush_index) else {
            continue;
        };
        let Some(brush_shader) = bsp.shaders.get(brush.shader) else {
            continue;
        };
        let water = brush_shader.contents & jka_assets::bsp::bathymetry::CONTENTS_WATER != 0;
        if !water && brush_shader.contents & (CONTENTS_SOLID | CONTENTS_TERRAIN) == 0 {
            continue;
        }
        let mut sides = Vec::with_capacity(brush.sides.len());
        let mut has_sky_side = false;
        let mut has_drawn_side = false;
        let mut drawn_underside = false;
        let mut top_z = f32::INFINITY;
        for side_index in brush.sides.clone() {
            let Some(side) = bsp.brush_sides.get(side_index) else {
                continue;
            };
            let Some(plane) = bsp.planes.get(side.plane) else {
                continue;
            };
            // q3map2 gives the bevels it adds to a brush `noshader`, without any flags. They are
            // never drawn, and must not make a physics_clip volume (costadelsol's palms) a roof.
            let surface_flags = bsp.shaders.get(side.shader).map_or(0, |shader| {
                let name = shader.name.split(|&c| c == 0).next().unwrap_or_default();
                if name.eq_ignore_ascii_case(b"noshader") { SURF_NODRAW } else { shader.surface_flags }
            });
            has_sky_side |= surface_flags & SURF_SKY != 0;
            has_drawn_side |= surface_flags & (SURF_SKY | SURF_NODRAW) == 0;
            drawn_underside |= plane.normal[2] < -1.0e-3 && surface_flags & (SURF_SKY | SURF_NODRAW) == 0;
            if plane.normal[2] > 0.999 {
                top_z = top_z.min(plane.distance);
            }
            sides.push(WeatherOcclusionSide {
                normal: plane.normal,
                distance: plane.distance,
            });
        }
        if sides.len() < 6 {
            continue;
        }
        if water {
            water_volumes.push(WeatherOcclusionBrush {
                mins_xy: [-sides[0].distance, -sides[2].distance],
                maxs_xy: [sides[1].distance, sides[3].distance],
                sides,
                drawn_underside,
            });
            continue;
        }
        if has_sky_side { continue; }
        // mp/ctf4 and 2010_16 park physics_clip/nodraw_solid volumes in open air.
        // They are solid to the player but nothing is drawn for them, so rain that
        // stopped on one would simply end in mid-air.
        if brush_shader.contents & CONTENTS_TRANSLUCENT != 0 && !has_drawn_side {
            continue;
        }
        // Only axial lids are shell candidates; a wedge or ramp has no `+Z` plane
        // and keeps `top_z` infinite, which must not read as "above the ceiling".
        if top_z.is_finite() && top_z >= cover_ceiling {
            continue;
        }
        let brush_min_x = -sides[0].distance;
        let brush_max_x = sides[1].distance;
        let brush_min_y = -sides[2].distance;
        let brush_max_y = sides[3].distance;
        if ![brush_min_x, brush_max_x, brush_min_y, brush_max_y]
            .into_iter()
            .all(f32::is_finite)
            || brush_min_x >= brush_max_x
            || brush_min_y >= brush_max_y
        {
            continue;
        }
        min_x = min_x.min(brush_min_x);
        min_y = min_y.min(brush_min_y);
        max_x = max_x.max(brush_max_x);
        max_y = max_y.max(brush_max_y);
        brushes.push(WeatherOcclusionBrush {
            mins_xy: [brush_min_x, brush_min_y],
            maxs_xy: [brush_max_x, brush_max_y],
            sides,
            drawn_underside,
        });
    }

    let mut triangles = Vec::new();
    let mut topography_triangles = Vec::new();
    let mut rain_water = Vec::new();
    for batch in &mesh.batches {
        let Some(surface) = bsp.surfaces.get(batch.surface) else {
            continue;
        };
        if surface.kind == SurfaceKind::Flare {
            continue;
        }
        let Some(shader) = bsp.shaders.get(batch.shader) else {
            continue;
        };
        if shader.surface_flags & (SURF_SKY | SURF_NODRAW) != 0 {
            continue;
        }
        let water = materials.get(batch.shader).is_some_and(|material| {
            !material.hidden && !material.sky && (material.water
                || shader.contents & jka_assets::bsp::bathymetry::CONTENTS_WATER != 0
                || shader.surface_flags & jka_assets::bsp::MATERIAL_MASK == 13)
        });
        let blocks_rain = shader.contents & (CONTENTS_SOLID | CONTENTS_TERRAIN) != 0;
        let holds_puddles = surface_holds_puddles(shader.contents, shader.surface_flags);
        for indices in mesh.indices[batch.indices.clone()].chunks_exact(3) {
            let (Some(a), Some(b), Some(c)) = (
                mesh.vertices.get(indices[0] as usize).map(|v| v.position),
                mesh.vertices.get(indices[1] as usize).map(|v| v.position),
                mesh.vertices.get(indices[2] as usize).map(|v| v.position),
            ) else {
                continue;
            };
            let ab = Vec3::from_array(b) - Vec3::from_array(a);
            let ac = Vec3::from_array(c) - Vec3::from_array(a);
            // Vertical/degenerate triangles have no XZ footprint for standing water
            // and cannot block vertically falling precipitation in the heightfield.
            if ab.cross(ac).z.abs() <= 1.0e-4 {
                continue;
            }
            for point in [a, b, c] {
                min_x = min_x.min(point[0]);
                min_y = min_y.min(point[1]);
                max_x = max_x.max(point[0]);
                max_y = max_y.max(point[1]);
            }
            let triangle = WeatherOcclusionTriangle {
                positions: [a, b, c],
                holds_puddles,
            };
            if water {
                rain_water.push(triangle.positions);
            }
            topography_triangles.push(triangle);
            if blocks_rain
                && matches!(surface.kind, SurfaceKind::Patch | SurfaceKind::Triangles)
                && [a, b, c].iter().any(|point| point[2] < cover_ceiling)
            {
                // Brush solids already provide their ordinary planar blocker faces.
                // Keep tessellated patches/triangle soups as blocker supplements.
                triangles.push(triangle);
            }
        }
    }
    if (brushes.is_empty() && triangles.is_empty() && topography_triangles.is_empty())
        || ![min_x, min_y, max_x, max_y].into_iter().all(f32::is_finite)
    {
        return None;
    }
    Some(WeatherOcclusionSource {
        min_xz: [min_x, -max_y],
        max_xz: [max_x, -min_y],
        brushes,
        triangles,
        topography_triangles,
        rain_water: rain_water.into(),
        water_volumes,
        heat: Vec::new(),
        glow: Vec::new(),
    })
}

/// Hot surfaces for weather snow, from the whole-surface heat that thermal vision
/// uses: lava, and explicit `q3map_surfacelight` emitters. Additive and glow stages
/// heat single texels, not the surface (landing pads, consoles): `bsp_glow_points`.
pub(in crate::scene) fn bsp_heat_triangles(
    bsp: &Bsp,
    mesh: &jka_assets::bsp::Mesh,
    materials: &[crate::materials::SurfaceMaterial],
) -> Vec<super::WeatherHeatTriangle> {
    const LAVA_REACH: f32 = 256.0;
    const LIGHT_REACH: f32 = 96.0;
    let mut heat = Vec::new();
    for batch in &mesh.batches {
        let (Some(surface), Some(material)) = (bsp.surfaces.get(batch.surface), materials.get(batch.shader)) else {
            continue;
        };
        if surface.kind == SurfaceKind::Flare || material.hidden || material.sky || material.water || material.acid_slime {
            continue;
        }
        let reach = if material.thermal_lava {
            LAVA_REACH
        } else if material.thermal_emission == 3 {
            LIGHT_REACH
        } else {
            continue;
        };
        for indices in mesh.indices[batch.indices.clone()].chunks_exact(3) {
            let point = |i: usize| mesh.vertices.get(indices[i] as usize).map(|v| v.position);
            if let (Some(a), Some(b), Some(c)) = (point(0), point(1), point(2)) {
                heat.push(super::WeatherHeatTriangle { positions: [a, b, c], reach });
            }
        }
    }
    heat
}

/// Bright spots of additive and glow stages, the ones thermal vision shows hot: small
/// lights set into a cool surface. About one point per `CELL` cube. Moving stages
/// are left out; they have no fixed place.
pub(in crate::scene) fn bsp_glow_points(
    bsp: &Bsp,
    mesh: &jka_assets::bsp::Mesh,
    materials: &[crate::materials::SurfaceMaterial],
    images: &[crate::materials::TextureData],
) -> Vec<[f32; 3]> {
    use crate::materials::{thermal_emission_stage, StageTexture};
    const STEP: f32 = 3.0;
    const CELL: f32 = 4.0;
    /// Strongest channel of an sRGB texel that counts as a light.
    const BRIGHT: f32 = 96.0;
    const MAX_POINTS: usize = 16_384;
    let mut samples_left = 4_000_000_usize;
    let mut cells = std::collections::HashSet::new();
    let mut points = Vec::new();
    for batch in &mesh.batches {
        let (Some(surface), Some(material)) = (bsp.surfaces.get(batch.surface), materials.get(batch.shader)) else {
            continue;
        };
        if surface.kind == SurfaceKind::Flare || material.hidden || material.sky || material.water || material.acid_slime
            || material.thermal_lava || !matches!(material.thermal_emission, 1 | 2)
        {
            continue;
        }
        for stage in &material.stages {
            if thermal_emission_stage(stage) == 0 || !stage.tc_mods.is_empty() || stage.animation.is_some()
                || !matches!(stage.tc_gen, jka_assets::shader::TcGen::Base)
            {
                continue;
            }
            let StageTexture::Image(index) = stage.texture else { continue };
            let Some(image) = images.get(index) else { continue };
            let (width, height) = (image.width as usize, image.height as usize);
            let Some(texels) = image.rgba.get(..width * height * 4).filter(|t| !t.is_empty()) else { continue };
            let bright = |uv: [f32; 2]| {
                let at = |t: f32, size: usize| {
                    let t = if image.clamp { t.clamp(0.0, 1.0) } else { t - t.floor() };
                    ((t * size as f32) as usize).min(size - 1)
                };
                let i = (at(uv[1], height) * width + at(uv[0], width)) * 4;
                (0..3).any(|k| f32::from(texels[i + k]) * stage.color[k] >= BRIGHT)
            };
            for indices in mesh.indices[batch.indices.clone()].chunks_exact(3) {
                let vertex = |i: usize| mesh.vertices.get(indices[i] as usize);
                let (Some(a), Some(b), Some(c)) = (vertex(0), vertex(1), vertex(2)) else { continue };
                let length = |p: [f32; 3], q: [f32; 3]| Vec3::from_array(p).distance(Vec3::from_array(q));
                let longest = length(a.position, b.position).max(length(b.position, c.position)).max(length(c.position, a.position));
                let n = ((longest / STEP).ceil() as usize).clamp(1, 1024);
                let samples = n * (n + 1) / 2;
                if samples > samples_left || points.len() >= MAX_POINTS { return points; }
                samples_left -= samples;
                for i in 0..n {
                    for j in 0..n - i {
                        let u = (i as f32 + 1.0 / 3.0) / n as f32;
                        let v = (j as f32 + 1.0 / 3.0) / n as f32;
                        let mix = |a: f32, b: f32, c: f32| a * (1.0 - u - v) + b * u + c * v;
                        if !bright(std::array::from_fn(|k| mix(a.texcoord[k], b.texcoord[k], c.texcoord[k]))) { continue; }
                        let point: [f32; 3] = std::array::from_fn(|k| mix(a.position[k], b.position[k], c.position[k]));
                        if cells.insert(point.map(|p| (p / CELL).floor() as i32)) { points.push(point); }
                    }
                }
            }
        }
    }
    points
}

// 2Retr0/GodotGrass uses 5 m tiles and 10 blades per meter at density 1.0.
// JKA map units are treated as 64 units / Godot meter in grass.rs. The common
// stock Yavin grass sprite density is 42; preserve authored relative density
// while calibrating that value to the GodotGrass demo's full-density spacing.
pub(in crate::scene) const GRASS_PATCH_SIZE: f32 = 5.0 * 64.0;

pub(in crate::scene) const GRASS_REFERENCE_SPRITE_DENSITY: f32 = 42.0;

pub(in crate::scene) const GRASS_FULL_DENSITY_SPACING: f32 = 64.0 / 10.0;

pub(in crate::scene) const GRASS_MIN_SPACING: f32 = 3.2;

pub(in crate::scene) const GRASS_MAX_SPACING: f32 = 96.0;

pub(in crate::scene) const GRASS_MAX_BLADES_PER_TRIANGLE: usize = 32768;
