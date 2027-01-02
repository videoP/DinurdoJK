// Deep snow (`q3map_dinurdoSnowDepth`): the world shaders' side of the tracks in renderer/deep_snow.rs. Around the
// player a CDLOD grid follows the track map (Tidewater's, as on the ocean: each level slides into the next, so none
// pops); beyond it the raised ground is the map's own mesh. Reading and light after wobble-fx's reading.mjs and
// ground.mjs (MIT, (c) 2026 dxu; renderer/deep_snow/LICENSE-wobble-fx.txt), put on the map's texture and baked light.
#ifndef DJK_ENABLE_DEEP_SNOW
#define DJK_ENABLE_DEEP_SNOW false
#endif
static const bool ENABLE_DEEP_SNOW = DJK_ENABLE_DEEP_SNOW;
// The snow's surface is wobble-fx's own (r_snowGround 2).
#ifndef DJK_ENABLE_SNOW_CRUST
#define DJK_ENABLE_SNOW_CRUST false
#endif
static const bool ENABLE_SNOW_CRUST = DJK_ENABLE_SNOW_CRUST;
// Snow with real depth is mostly made ahead (r_deepSnowMaterial 1): Fluid Ninja's color and drifts without its search for the
// drifts' depth, and up close the crust from one tile.
#ifndef DJK_ENABLE_SNOW_BAKED
#define DJK_ENABLE_SNOW_BAKED false
#endif
static const bool ENABLE_SNOW_BAKED = DJK_ENABLE_SNOW_BAKED;
static const uint MATERIAL_FLAG_DEEP_SNOW = 0x80000000u;

struct DeepSnowParams {
    // The middle glides with the player while the maps move on in steps, or their ends would jump.
    float4 window; // middle x, z (units), half width of the sharp map that is always there (units), units per metre
    float4 map;    // cells across, units per cell, 1 = tracks are kept, 1 = melted snow leaves water (r_snowMelt 2)
    float4 sun;    // toward the sun; w: 1 while it snows
    float4 eye;    // metres: x, height over the ground, z; w: height of that ground
    float4 look;   // glow, glints, half width of the wide map that is always there (units), its metres per cell
    // Upstream's sky at the height of the map's sun, as its picture exposes it.
    float4 sunlight; // w: the map's light in the open
    float4 sky_up;   // on level snow; w: the map's light in the shade, as a part of that
    float4 sky_side; // on snow that tips 45 degrees; w: cells across the wide map
    float4 sky_lean; // how much more of it where that faces the sun; w: brightness of upstream's level snow in the shade, as a part of that in the sun
    float4 levels[5]; // where a level starts to slide, 1 / how long it takes, metres between corners; w of the first three: what makes the map's snow in the open white
    // The round shadows of cg_shadows 1: how many; then middle and radius, and how dark, from which height to which.
    float4 blobs;
    float4 blob[32];
};
// r: height of the snow in metres, g: without the tracks; in the largest copy its last bit says whether there is one.
[[vk::binding(45, 3)]] Texture2D<float4> deep_snow_heights : register(t45, space3);
// Slope the tracks added, melted, loose.
[[vk::binding(46, 3)]] Texture2D<float4> deep_snow_detail : register(t46, space3);
// How much sun is open, snow in its way, height of the shade, how much sky is seen. Smoothed between the cells they
// were worked out in, which the smaller copy still has.
[[vk::binding(47, 3)]] Texture2D<float4> deep_snow_light : register(t47, space3);
[[vk::binding(48, 3)]] Texture2D<float4> deep_snow_glow : register(t48, space3);
[[vk::binding(49, 3)]] ConstantBuffer<DeepSnowParams> deep_snow_params : register(b49, space3);

// The map's own corners of each raised triangle, so that the grid looks exactly like the ground it stands for.
struct DeepSnowCorner {
    float4 position; // w: baked ambient occlusion
    float4 uv;       // texture, lightmap
    float4 color;
    float4 normal;   // w: how high the snow stands over the ground, units
};
struct DeepSnowTriangle {
    DeepSnowCorner corners[3];
    float4 ground[3]; // normal of the ground under each corner
    uint4 info; // world batch, BSP surface
};
// The wide map: height of the snow in metres.
[[vk::binding(53, 3)]] Texture2D<float4> deep_snow_wide_height : register(t53, space3);
// Slope of the snow over its ground, slope of the ground.
[[vk::binding(54, 3)]] Texture2D<float4> deep_snow_wide_shape : register(t54, space3);
// How much sun is open, sunlight that lands, 0, how much sky is seen.
[[vk::binding(55, 3)]] Texture2D<float4> deep_snow_wide_light : register(t55, space3);
// crystals.mjs: which way a heap of ice faces, and how high it lies; how clumps tip the surface.
[[vk::binding(56, 3)]] Texture2D<float4> snow_crystals : register(t56, space3);
[[vk::binding(57, 3)]] Texture2D<float4> snow_clods : register(t57, space3);
// Both in one tile of SNOW_GRAIN_SIZE metres: how they tip the surface, halfway meaning not at all, and how high they lie.
[[vk::binding(58, 3)]] Texture2D<float4> snow_grain : register(t58, space3);
// What the drifts' fluid left this tick: how the density changes over a step in both directions, halfway meaning not at
// all, and the density. And the same of its large tile, with half of what both tiles add to the density.
[[vk::binding(59, 3)]] Texture2D<float4> snow_drifts : register(t59, space3);
[[vk::binding(60, 3)]] Texture2D<float4> snow_drift_tile : register(t60, space3);
// For each block of 16 cells of the sharp map: as many cells around any spot in it hold no edge (`DEEP_SNOW_CLIFF`).
[[vk::binding(61, 3)]] Texture2D<float4> deep_snow_edge_free : register(t61, space3);
static const float SNOW_GRAIN_SIZE = 1.2;
static const float SNOW_GRAIN_STEEPEST = 1.5;
// Which triangle lies under a cell, from 1. DEEP_SNOW_RIM: the snow is about to end here.
static const uint DEEP_SNOW_RIM = 0x80000000u;
[[vk::binding(50, 3)]] Texture2D<uint4> deep_snow_owner : register(t50, space3);
[[vk::binding(51, 3)]] StructuredBuffer<DeepSnowTriangle> deep_snow_triangles : register(t51, space3);
// Corner x, z and size of each piece of the grid in metres, level.
struct DeepSnowNodes { float4 nodes[512]; };
[[vk::binding(52, 3)]] ConstantBuffer<DeepSnowNodes> deep_snow_nodes : register(b52, space3);

bool deep_snow_flagged(uint material_word) { return ENABLE_DEEP_SNOW && (material_word & MATERIAL_FLAG_DEEP_SNOW) != 0u; }

// Ground that is not snow itself has some only while it snows.
bool deep_snow_material(uint material_word) {
    return deep_snow_flagged(material_word) && deep_snow_params.map.z > 0.5
        && (is_authored_snow(material_word) || deep_snow_params.sun.w > 0.5);
}

// reading.mjs `sharpness`: 1 in the window, fading out before its edge.
float deep_snow_edge(float2 p) {
    let edge = abs(p - deep_snow_params.window.xy) / deep_snow_params.window.z;
    return max(edge.x, edge.y);
}
float deep_snow_sharpness(float2 p) { return 1.0 - smoothstep(0.84, 0.93, deep_snow_edge(p)); }
// Past this the map's own mesh shows, and a little before it, or light would come through where they meet.
static const float DEEP_SNOW_END = 0.95;

// Heights at a place in metres on one level of the map, between its cells. z: 0 where there is no snow.
// Bilinear by hand: a spot without snow must not pull its neighbours down, nor one on another floor (a roof).
static const float DEEP_SNOW_CLIFF = 0.5;
float3 deep_snow_read(float2 p, int level) {
    let n = int(deep_snow_params.map.x) >> level;
    let at = p * deep_snow_params.window.w / (deep_snow_params.map.y * float(1 << level)) - 0.5;
    let c = int2(floor(at));
    let f = at - float2(c);
    float3 sum = float3(0.0);
    // The floor here is that of the nearest spot with snow.
    float2 heights[4];
    float best = 0.0;
    float here = 0.0;
    for (int i = 0; i < 4; i++) {
        let step = int2(i & 1, i >> 1);
        heights[i] = deep_snow_heights.Load(int3(((c + step) % n + n) % n, level)).rg;
        let share = (step.x == 1 ? f.x : 1.0 - f.x) * (step.y == 1 ? f.y : 1.0 - f.y);
        if (heights[i].x > -5000.0 && share > best) { best = share; here = heights[i].y; }
    }
    for (int i = 0; i < 4; i++) {
        let step = int2(i & 1, i >> 1);
        let h = heights[i];
        let share = (step.x == 1 ? f.x : 1.0 - f.x) * (step.y == 1 ? f.y : 1.0 - f.y);
        if (h.x > -5000.0 && abs(h.y - here) < DEEP_SNOW_CLIFF * (level == 5 ? 2.0 : 1.0)) { sum += float3(h, 1.0) * share; }
    }
    return sum.z > 1e-4 ? float3(sum.xy / sum.z, 1.0) : float3(0.0);
}
float deep_snow_height(float2 p, float level) {
    let first = clamp(level, 0.0, 5.0);
    for (int l = int(first); l <= 5; l++) {
        let here = deep_snow_read(p, l);
        if (here.z < 0.5) { continue; }
        var h = here.xy;
        let next = deep_snow_read(p, min(l + 1, 5));
        if (next.z > 0.5 && l == int(first) && abs(next.y - h.y) < DEEP_SNOW_CLIFF) { h = lerp(h, next.xy, frac(first)); }
        // Out at the edge it lies on the map's own mesh.
        return lerp(h.y, h.x, deep_snow_sharpness(p * deep_snow_params.window.w));
    }
    return deep_snow_params.eye.w;
}

// Tidewater's cdlodPlace (WaterMaterial): a corner on its level's lattice slides toward the next wider one, level by
// level. x, z and the metres between corners there.
float3 deep_snow_place(float4 node, float2 grid) {
    let lod = int(node.w) - 8;
    var m = deep_snow_params.levels[lod];
    var w = floor(round(node.xy / m.z * 64.0) / 64.0 + grid * node.z / m.z + 1.0 / 256.0) * m.z;
    var spacing = m.z;
    for (int j = lod; j < 5; j++) {
        m = deep_snow_params.levels[j];
        let far = length(deep_snow_params.eye.xyz - float3(w.x, 0.0, w.y));
        let k = clamp((far - m.x) * m.y, 0.0, 1.0);
        spacing = m.z * (k + 1.0);
        if (k <= 0.0) { break; }
        let cell = round(w / m.z);
        w = (cell - frac(cell * 0.5) * 2.0 * k) * m.z;
        // A partly collapsed level leaves every wider level uncollapsed.
        if (k < 1.0) { break; }
    }
    return float3(w, spacing);
}

// Instance 0 is the map's mesh. The grid's instances are (world batch + 1) * 512 + its piece.
float3 deep_snow_vertex(float3 position, uint material_word, uint instance_index) {
    if (instance_index == 0u || !deep_snow_material(material_word)) { return position; }
    let place = deep_snow_place(deep_snow_nodes.nodes[instance_index & 511u], position.xz);
    let size = deep_snow_params.map.y / deep_snow_params.window.w;
    return float3(place.x, deep_snow_height(place.xy, log2(place.z / size)), place.y) * deep_snow_params.window.w;
}

uint deep_snow_under(float2 p) {
    let n = int(deep_snow_params.map.x);
    return deep_snow_owner.Load(int3((int2(floor(p / deep_snow_params.map.y)) % n + n) % n, 0)).r;
}

// Metres between the grid's corners this far from the eye, at most.
float deep_snow_spacing(float3 world) {
    let far = length(deep_snow_params.eye.xyz - float3(world.x, 0.0, world.z) / deep_snow_params.window.w * float3(1.0, 0.0, 1.0));
    float spacing = deep_snow_params.levels[0].z;
    for (int j = 0; j < 5; j++) { if (far > deep_snow_params.levels[j].x) { spacing = deep_snow_params.levels[j].z * 2.0; } }
    return spacing;
}

// Whether the map's mesh stays at a spot under the grid. under: `deep_snow_under`, here: the cell's heights.
bool deep_snow_keeps_mesh(float3 world, uint under, float2 here) {
    // A track may go deeper than the mesh.
    if ((asuint(here.y) & 1u) != 0u) { return false; }
    // Only the map's mesh ends exactly where the snow does.
    if ((under & DEEP_SNOW_RIM) != 0u) { return true; }
    // Neither does the grid reach the foot of a wall with snow on top, or the edge up there.
    let n = int(deep_snow_params.map.x);
    let reach = max(deep_snow_spacing(world) * 2.0 * deep_snow_params.window.w / deep_snow_params.map.y, 2.0);
    // The whole block keeps it: where the grid sags between its corners, a mesh that is gone leaves holes. A cell more, as
    // the spots are rounded down.
    let block = ((int2(floor(world.xz / deep_snow_params.map.y)) % n + n) % n) / 16;
    return reach + 1.0 > deep_snow_edge_free.Load(int3(block, 0)).r;
}

// The map's mesh gives way where the grid stands for it. Another floor's snow may lie over or under this one; the
// map holds only one.
bool deep_snow_hidden(float3 world, uint material_word, bool main_view) {
    if (!deep_snow_material(material_word) || !main_view || deep_snow_edge(world.xz) >= DEEP_SNOW_END - 0.01) { return false; }
    let under = deep_snow_under(world.xz);
    if (under == 0u) { return false; }
    let n = int(deep_snow_params.map.x);
    let here = deep_snow_heights.Load(int3((int2(floor(world.xz / deep_snow_params.map.y)) % n + n) % n, 0)).rg;
    return abs(here.y - world.y / deep_snow_params.window.w) < 0.25 && !deep_snow_keeps_mesh(world, under, here);
}

// Whether the untrodden snow ends or drops within so many cells. The wall of a track is none.
bool deep_snow_cliff(float3 world, float untrodden, float reach) {
    let n = int(deep_snow_params.map.x);
    for (int i = 0; i < 8; i++) {
        let angle = float(i) * 0.785398;
        let c = int2(floor(world.xz / deep_snow_params.map.y + float2(cos(angle), sin(angle)) * reach));
        if (abs(deep_snow_heights.Load(int3((c % n + n) % n, 0)).g - untrodden) > DEEP_SNOW_CLIFF) { return true; }
    }
    return false;
}

// Turns a spot on the grid into the same spot of the map's mesh, `top` its height there. False where that is not this
// batch's.
bool deep_snow_surface(inout VertexOut spot, out float top, out float3 ground) {
    top = spot.world_position.y;
    ground = float3(0.0);
    let batch = spot.shell_kind - 1u;
    spot.shell_kind = 0u;
    let under = deep_snow_under(spot.world_position.xz);
    let id = under & ~DEEP_SNOW_RIM;
    if (id == 0u || deep_snow_edge(spot.world_position.xz) >= DEEP_SNOW_END || !deep_snow_material(material_flags_w())) { return false; }
    let t = deep_snow_triangles[id - 1u];
    if (t.info.x != batch) { return false; }
    // Where snow on a roof meets snow on the ground the grid spans the wall between them.
    let cells = int(deep_snow_params.map.x);
    let here = deep_snow_heights.Load(int3((int2(floor(spot.world_position.xz / deep_snow_params.map.y)) % cells + cells) % cells, 0)).rg;
    let y = spot.world_position.y / deep_snow_params.window.w;
    let a = t.corners[0];
    let b = t.corners[1];
    let c = t.corners[2];
    let ab = b.position.xz - a.position.xz;
    let ac = c.position.xz - a.position.xz;
    let p = spot.world_position.xz - a.position.xz;
    let area = ab.x * ac.y - ac.x * ab.y;
    let v = (p.x * ac.y - ac.x * p.y) / area;
    let w = (ab.x * p.y - p.x * ab.y) / area;
    let u = 1.0 - v - w;
    top = a.position.y * u + b.position.y * v + c.position.y * w;
    let depth = a.normal.w * u + b.normal.w * v + c.normal.w * w;
    let room = 0.05 + 0.3 * deep_snow_spacing(spot.world_position);
    if (y > max(here.x, top / deep_snow_params.window.w) + room || y < (top - depth) / deep_snow_params.window.w - room) { return false; }
    // Over such a mesh the grid's wide triangles would hang as loose sheets that change with every step.
    if (y > max(here.x, top / deep_snow_params.window.w) + 0.01 && deep_snow_keeps_mesh(spot.world_position, under, here)) { return false; }
    // A cell reaches past the edge of its triangle, where there may be nothing but the wall below.
    if (min(u, min(v, w)) * sqrt(abs(area)) < 0.05 && y < here.x - room
        && deep_snow_cliff(spot.world_position, here.y, max(deep_snow_spacing(spot.world_position) * 2.0 * deep_snow_params.window.w / deep_snow_params.map.y, 2.0))) { return false; }
    VertexIn corner = (VertexIn)0;
    corner.position = spot.world_position;
    let uv = a.uv * u + b.uv * v + c.uv * w;
    corner.uv = uv.xy;
    corner.lightmap_uv = uv.zw;
    corner.normal = normalize(a.normal.xyz * u + b.normal.xyz * v + c.normal.xyz * w);
    spot.uv = generated_uv(corner);
    spot.lightmap_uv = uv.zw;
    spot.color = a.color * u + b.color * v + c.color * w;
    spot.world_normal = corner.normal;
    ground = t.ground[0].xyz * u + t.ground[1].xyz * v + t.ground[2].xyz * w;
    spot.sky_dir_ao.w = a.position.w * u + b.position.w * v + c.position.w * w;
    let count = djk_length_legacy_dlight_surface_masks();
    let surface = t.info.y;
    if (ENABLE_LEGACY_DLIGHTS) { spot.legacy_dlight_bits = surface < count ? legacy_dlight_surface_masks[surface] : 0xffffffffu; }
    if (ENABLE_BAKED_SUN_RELIGHT && surface < count / 5u) {
        let first = count / 5u + surface * 4u;
        spot.baked_sun_fit = asfloat(uint4(legacy_dlight_surface_masks[first], legacy_dlight_surface_masks[first + 1u],
            legacy_dlight_surface_masks[first + 2u], legacy_dlight_surface_masks[first + 3u]));
    }
    return true;
}

// Snow's light, as upstream's sky gives it. sun: how much sunlight arrives, 1 head-on; glint: what crystals add.
// sky: the sky's light; open: how much of the sky is seen, with what bounces. pits: how deep the gaps are.
// flat_sun: how squarely the sun meets the bare ground, which the map's light knows. lit: 0 in the map's own shade.
// lift: what brings that shade to upstream's. amount: how much of the surface is snow. melt: `weather_melt_curves`.
struct DeepSnowShading { float3 normal; float3 sky; float3 sun; float3 glint; float3 open; float pits; float flat_sun; float lit; float lift; float blue; float amount; float3 melt; };
DeepSnowShading snow_unlit(float3 normal) {
    DeepSnowShading o;
    o.normal = normal;
    o.sky = deep_snow_params.sky_up.rgb;
    o.sun = float3(max(deep_snow_params.sun.y, 0.0));
    o.glint = float3(0.0);
    o.open = float3(1.0);
    o.pits = 1.0;
    o.flat_sun = o.sun.x;
    o.lit = 1.0;
    o.lift = 1.0;
    o.blue = deep_snow_params.look.x;
    o.amount = 1.0;
    o.melt = float3(0.0);
    return o;
}

// reading.mjs: how much of each color fresh snow sends back.
static const float3 SNOW_WHITE = float3(0.91, 0.94, 0.97);
// Fresh snow in full light, in upstream's picture.
static const float3 SNOW_CRUST_COLOR = float3(0.823, 0.85, 0.877);
float snow_brightness(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }
// picture.mjs: squeeze every brightness onto a screen.
float3 snow_squeeze(float3 x) {
    let p = pow(max(x, float3(0.0)), float3(1.38));
    return min(float3(1.0), 1.05 * p / (p + 0.42));
}
// Whether the map's light is that of the open or of the shade, `light` being its lightmap as it is stored. Snow throws so
// much light about that its shade is never as black as some maps have it.
void snow_take_light(inout DeepSnowShading s, float3 light) {
    let here = max(snow_brightness(light) / max(deep_snow_params.sunlight.w, 1e-3), 1e-3);
    let shade = deep_snow_params.sky_up.w;
    let least = max(deep_snow_params.sky_lean.w, shade);
    s.lit = saturate((here - shade) / (1.0 - shade));
    let bright = here < shade ? here / shade * least : least + (1.0 - least) * (here - shade) / (1.0 - shade);
    s.lift = lerp(1.0, clamp(bright / here, 1.0, 16.0), min(s.blue, 1.0));
}

// The map's light times what upstream's picture makes of this spot, against bare level ground in the same light.
float3 deep_snow_baked(DeepSnowShading s, float3 light) {
    let sun = deep_snow_params.sunlight.rgb * s.lit;
    let here = SNOW_WHITE * (sun * s.sun + s.sky) * s.pits;
    let seen = snow_squeeze(here);
    let level = snow_squeeze(SNOW_WHITE * (sun * s.flat_sun + deep_snow_params.sky_up.rgb));
    // In the open the map's light has its color already. In the shade it does not know how blue snow is.
    var tint = seen / max(lerp(float3(snow_brightness(level)), level, s.lit), float3(1e-3));
    tint = max(lerp(float3(snow_brightness(tint)), tint, s.blue), float3(0.0));
    // Where the map's own shade is softer, so is what the snow shades.
    let least = deep_snow_params.sky_lean.w;
    tint = lerp(float3(1.0), tint, (1.0 - max(least, deep_snow_params.sky_up.w)) / (1.0 - least));
    let flash = snow_squeeze(here + SNOW_WHITE * sun * s.glint) - seen;
    if (ENABLE_SNOW_CRUST) { tint *= lerp(float3(deep_snow_params.levels[0].w, deep_snow_params.levels[1].w, deep_snow_params.levels[2].w), float3(1.0), s.melt.x); }
    // Bare ground lies in the same shadows but is not as bright as snow.
    return light * lerp(float3(1.0), tint * lerp(s.lift, 1.0, s.melt.x), s.amount) + flash * (s.amount * (1.0 - s.melt.x));
}
// With the sun's part relighting worked out, the rest has the sky's own color.
float3 deep_snow_relight(DeepSnowShading s, float3 light, float3 sun) {
    let direct = min(sun, light);
    let arrives = (s.sun + s.glint * (1.0 - s.melt.x)) / max(s.flat_sun, 0.05);
    return lerp(light, ((light - direct) * s.open + direct * arrives) * s.pits, s.amount);
}

// sky.mjs `skylightOn`, from what it gives level snow and snow that tips 45 degrees.
float3 snow_skylight(float3 normal) {
    let tips = length(normal.xz) * 1.41421;
    let toward = deep_snow_params.sun.xz / max(length(deep_snow_params.sun.xz), 1e-4);
    return max(lerp(deep_snow_params.sky_up.rgb, deep_snow_params.sky_side.rgb, min(tips, 1.0))
        + deep_snow_params.sky_lean.rgb * clamp(dot(normal.xz, toward) * 1.41421, -1.0, 1.0), float3(0.0));
}

// noise.mjs
uint deep_snow_scramble(uint x) { x ^= x >> 16u; x *= 0x7feb352du; x ^= x >> 15u; x *= 0x846ca68bu; return x ^ (x >> 16u); }
float deep_snow_random(inout uint seed) { seed = deep_snow_scramble(seed + 0x9e3779b9u); return float(seed >> 8u) / 16777216.0; }

// sparkle.mjs: every glint is a crystal face that mirrors the sun into the lens. Upstream draws each as a point; here a
// pixel looks for the one crystal of its square, so one that reaches into the next square is cut off there.
float3 deep_snow_glints(float2 p, float2 dx, float2 dy, float3 normal, float3 view, float3 sun, float far) {
    let area = dx.x * dy.y - dx.y * dy.x;
    if (abs(area) < 1e-14) { return float3(0.0); }
    let aim = normalize(sun + view);
    // Their faces lean at most 48 degrees from the snow.
    if (dot(normal, aim) < 0.66) { return float3(0.0); }
    // Each set of squares is for twice as far as the last. Upstream lets two overlap.
    let steps = log2(max(far, 0.22) / 0.22);
    let level = int(round(steps));
    let past = steps - float(level);
    let size = 2.7 * 0.22 * exp2(float(level)) / 320.0;
    let cell = int2(floor(p / size));
    // One number for the place and the chance: nearly every pixel stops after it.
    uint seed = deep_snow_scramble(uint(cell.x) * 0x8da6b343u + uint(cell.y) * 0xd8163841u + uint(level) * 0xcb1ab31fu);
    let d = p - (float2(cell) + 0.15 + 0.7 * float2(float(seed & 1023u), float((seed >> 10u) & 1023u)) / 1023.0) * size;
    // In pixels.
    let from = float2(d.x * dy.y - d.y * dy.x, dx.x * d.y - dx.y * d.x) / area;
    let apart = dot(from, from);
    // As many on the screen near and far.
    if (apart > 4.0 || float(seed >> 20u) / 4095.0 > 0.5 * exp2(-2.0 * past)) { return float3(0.0); }
    float lined = 0.0;
    for (int i = 0; i < 5; i++) {
        let around = 6.2831853 * deep_snow_random(seed);
        let upward = deep_snow_random(seed) * 2.0 - 1.0;
        let side = sqrt(1.0 - upward * upward) * float2(cos(around), sin(around));
        lined = max(lined, dot(normalize(normal * 1.35 + float3(side.x, upward, side.y)), aim));
    }
    let flash = smoothstep(0.990, 1.0, lined);
    if (flash <= 0.0) { return float3(0.0); }
    // A few blaze. Most barely show.
    let luck = deep_snow_random(seed);
    let luck6 = pow(luck, 6.0);
    let strength = (0.030 + 0.10 * luck + 0.9 * luck6 + 5.0 * luck6 * luck6 * luck6) * clamp(3.2 / far, 0.25, 1.0);
    float3 color = float3(0.215, 0.275, 0.36) * 95.0 * strength * flash;
    // Some light goes through the ice instead of bouncing off, and splits into colors.
    if (deep_snow_random(seed) < 0.28) {
        let x = frac(deep_snow_random(seed) + (1.0 - lined) * 100.0);
        color *= lerp(float3(1.0), 2.1 * clamp(1.5 - abs(4.0 * float3(x) - float3(1.0, 2.0, 3.0)), 0.0, 1.0), 0.62);
    }
    // Without a ceiling a single pixel could set off the bloom.
    return min(color * exp(-3.0 * apart / 1.2) * 1.6, float3(12.0));
}

float2 snow_slope(float3 normal) { return -normal.xz / max(normal.y, 0.2); }
float3 snow_normal(float2 slope) { return normalize(float3(-slope.x, 1.0, -slope.y)); }

// noise.mjs
float snow_wave(float2 p) {
    let c = int2(floor(p));
    let f = frac(p);
    let blend = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    float corner[4];
    for (int i = 0; i < 4; i++) {
        let step = int2(i & 1, i >> 1);
        uint seed = deep_snow_scramble(uint(c.x + step.x) + deep_snow_scramble(uint(c.y + step.y) + 0x9e3779b9u));
        let angle = 6.2831853 * deep_snow_random(seed);
        corner[i] = dot(float2(cos(angle), sin(angle)), f - float2(step));
    }
    return 1.5 * lerp(lerp(corner[0], corner[1], blend.x), lerp(corner[2], corner[3], blend.x), blend.y);
}

// ground.mjs `crust`: clumps and crystals from one side. How they tip the surface, and how deep the gaps are.
float2 snow_turn(float2 p) { return float2(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y); }
float3 snow_crust_side(float2 p, float2 dx, float2 dy, float rough) {
    const float small = 0.30;
    const float large = 0.81;
    let q = snow_turn(p);
    let qx = snow_turn(dx);
    let qy = snow_turn(dy);
    let lumps = snow_clods.SampleGrad(tw_receiver::smpAnisoRepeat, p / 1.1, dx / 1.1, dy / 1.1).xy * (0.085 + 0.42 * rough)
        + snow_clods.SampleGrad(tw_receiver::smpAnisoRepeat, q / 0.41, qx / 0.41, qy / 0.41).xy * (0.05 + 0.28 * rough);
    let ice = snow_crystals.SampleGrad(tw_receiver::smpAnisoRepeat, p / small, dx / small, dy / small);
    let more = snow_crystals.SampleGrad(tw_receiver::smpAnisoRepeat, q / large, qx / large, qy / large);
    // Seen from further off, crystals blur into an even surface. Real snow stays grainy, so the smaller they get, the
    // more each one counts.
    let shrunk = max(length(dx), length(dy)) / small * 1024.0;
    let keep = clamp(sqrt(shrunk), 1.0, 2.6);
    return float3(lumps - ice.xy * 0.46 * keep - more.xy * (0.10 + 0.30 * rough) * keep, lerp(ice.z, more.z, 0.15 + 0.3 * rough));
}
// `place`, dx, dy and far in metres. The surface with the crust on it, and its pits in w.
float4 snow_crust(float3 place, float3 dx, float3 dy, float3 up, float rough, float far) {
    // From above, and from the side where the snow is steep, so it never stretches.
    float3 sides = pow(abs(up), float3(5.0)) * float3(1.0, 1.6, 1.0);
    sides /= sides.x + sides.y + sides.z;
    float3 tip = float3(0.0);
    float pits = 0.0;
    if (sides.y > 0.03) { let c = snow_crust_side(place.xz, dx.xz, dy.xz, rough); tip += sides.y * float3(c.x, 0.0, c.y); pits += sides.y * c.z; }
    if (sides.x > 0.03) { let c = snow_crust_side(place.zy, dx.zy, dy.zy, rough); tip += sides.x * float3(0.0, c.y, c.x); pits += sides.x * c.z; }
    if (sides.z > 0.03) { let c = snow_crust_side(place.xy, dx.xy, dy.xy, rough); tip += sides.z * float3(c.x, c.y, 0.0); pits += sides.z * c.z; }
    // Grain is strong in some patches and almost gone in others.
    let q = place.xz * 0.9 + 11.0;
    let patches = 0.5 * snow_wave(q) + 0.25 * snow_wave(float2(1.62 * q.x - 1.18 * q.y, 1.18 * q.x + 1.62 * q.y) + 17.3);
    let patchy = 0.62 + 0.55 * smoothstep(-0.5, 0.6, patches);
    // Right in front of the lens you look into the gaps between the crystals.
    let close = smoothstep(0.95, 0.35, far);
    let fine = normalize(up - tip * patchy * (1.0 + 0.35 * close));
    return float4(fine, lerp(1.0, lerp(0.50 + 0.84 * pits, 0.40 + 1.02 * pits, close), 0.85 * patchy));
}

// `snow_crust` from the one tile, in one read. Fluid Ninja's own drifts make it patchy.
float4 snow_crust_baked(float3 place, float3 dx, float3 dy, float3 up, float rough, float far) {
    // From above, or where the snow is steep from the side, so it never stretches.
    let side = up.y < 0.6 ? (abs(up.x) > abs(up.z) ? 1 : 2) : 0;
    let p = side == 0 ? place.xz : (side == 1 ? place.zy : place.xy);
    let px = side == 0 ? dx.xz : (side == 1 ? dx.zy : dx.xy);
    let py = side == 0 ? dy.xz : (side == 1 ? dy.zy : dy.xy);
    let tile = snow_grain.SampleGrad(tw_receiver::smpAnisoRepeat, p / SNOW_GRAIN_SIZE, px / SNOW_GRAIN_SIZE, py / SNOW_GRAIN_SIZE).xyz;
    // As in snow_crust_side: the smaller the crystals get, the more each one counts.
    let keep = clamp(sqrt(max(length(px), length(py)) / 0.30 * 1024.0), 1.0, 2.6);
    let c = (tile.xy * 2.0 - 1.0) * (SNOW_GRAIN_STEEPEST * keep * (1.0 + 1.2 * rough));
    let tip = side == 0 ? float3(c.x, 0.0, c.y) : (side == 1 ? float3(0.0, c.y, c.x) : float3(c.x, c.y, 0.0));
    let close = smoothstep(0.95, 0.35, far);
    return float4(normalize(up - tip * 0.9 * (1.0 + 0.35 * close)), lerp(1.0, lerp(0.50 + 0.84 * tile.z, 0.40 + 1.02 * tile.z, close), 0.765));
}

// Whether a map holds the snow at this height: in the cell under it or, at an edge, in one beside. Each map holds one floor.
bool snow_floor(Texture2D<float4> heights, float2 at, int n, float y) {
    for (int i = 0; i < 5; i++) {
        let beside = i == 0 ? float2(0.0) : (i < 3 ? float2(float(i * 2 - 3), 0.0) : float2(0.0, float(i * 2 - 7)));
        let there = heights.Load(int3((int2(floor(at + beside * 1.5)) % n + n) % n, 0)).rg;
        if (abs(there.x - y) < 0.35 || abs(there.y - y) < 0.35) { return true; }
    }
    return false;
}

// What makes Fluid Ninja's drifts stand out in its own light (ninja_snow_ground_light): how squarely they face a light 60
// degrees off the ground's normal, against the ground itself.
float snow_drift_light(float2 drift) {
    let toward = deep_snow_params.sun.xz / max(length(deep_snow_params.sun.xz), 1e-4);
    return clamp((1.0 - 1.732 * dot(drift, toward)) / sqrt(1.0 + dot(drift, drift)), 0.0, 2.0);
}

// How much the round shadows under players (cg_shadows 1) take here. On snow with tracks a flat mark would lie over the
// hollows and be cut off by the lumps. Stock's gfx/damage/shadow as a curve, blended as `legacy_blob_alpha` does.
float snow_blobs(float3 world) {
    float left = 1.0;
    for (int i = 0; i < int(deep_snow_params.blobs.x); i++) {
        let at = deep_snow_params.blob[i * 2];
        let how = deep_snow_params.blob[i * 2 + 1];
        let apart = length(world.xz - at.xz) / at.w;
        if (apart >= 0.96 || world.y < how.y || world.y > how.z) { continue; }
        left *= pow(1.0 - min(0.51 * how.x * (1.0 - smoothstep(0.0, 0.96, apart)), 1.0), 2.2);
    }
    return 1.0 - left;
}

// Deep snow: the sharp map near the player, the wide one around it, and past that the mesh alone. mesh: the raised
// mesh's normal; ground: that of the ground under it, 0 where the mesh does not say. dx, dy: how far apart the pixels
// lie, metres. drift: slope of Fluid Ninja's drifts, where they take part in this light.
DeepSnowShading deep_snow_shading(float3 world, float3 dx, float3 dy, float3 mesh, float3 ground, float2 drift, bool snow) {
    let units = deep_snow_params.window.w;
    let place = world / units;
    DeepSnowShading o = snow_unlit(normalize(mesh));
    if (!snow) { return o; }
    let mesh_slope = snow_slope(o.normal);
    let sharp_side = deep_snow_params.map.x * deep_snow_params.map.y / units;
    let wide_side = deep_snow_params.sky_side.w * deep_snow_params.look.w;
    let away = abs(world.xz - deep_snow_params.window.xy);
    var wide = 1.0 - smoothstep(0.80, 0.97, max(away.x, away.y) / deep_snow_params.look.z);
    var sharp = deep_snow_sharpness(world.xz);
    // The grid only ever stands for the floor that the map holds.
    if (sharp > 0.0 && dot(ground, ground) <= 0.1 && !snow_floor(deep_snow_heights, world.xz / deep_snow_params.map.y, int(deep_snow_params.map.x), place.y)) { sharp = 0.0; }
    // The sharp map's light has the wide one's in it, so that only counts where the sharp one ends, or for a ground nobody knows.
    if (sharp >= 1.0 && dot(ground, ground) > 0.1) { wide = 0.0; }
    if (wide > 0.0 && !snow_floor(deep_snow_wide_height, place.xz / deep_snow_params.look.w, int(deep_snow_params.sky_side.w), place.y)) { wide = 0.0; }
    // Slope of the ground, and of the snow over it.
    var under = mesh_slope;
    var over = float2(0.0);
    var sun_open = 1.0;
    var sky_open = 1.0;
    let sun = deep_snow_params.sun.xyz;
    var glow = float3(1.0);
    if (wide > 0.0) {
        let uv = place.xz / wide_side;
        let shape = deep_snow_wide_shape.SampleGrad(tw_receiver::smpAnisoRepeat, uv, dx.xz / wide_side, dy.xz / wide_side);
        let light = deep_snow_wide_light.SampleGrad(tw_receiver::smpLinearRepeat, uv, dx.xz / wide_side, dy.xz / wide_side);
        under = lerp(mesh_slope, shape.zw, wide);
        over = shape.xy * wide;
        sun_open = lerp(1.0, light.r, wide);
        sky_open = lerp(1.0, light.a, wide);
        glow = float3(light.g);
    }
    if (dot(ground, ground) > 0.1) { under = snow_slope(normalize(ground)); }
    o.flat_sun = max(dot(snow_normal(under), sun), 0.0);
    glow = lerp(float3(o.flat_sun), glow, wide);
    var rough = 0.0;
    if (sharp > 0.0) {
        let uv = place.xz / sharp_side;
        let detail = deep_snow_detail.SampleGrad(tw_receiver::smpAnisoRepeat, uv, dx.xz / sharp_side, dy.xz / sharp_side);
        let light = deep_snow_light.SampleGrad(tw_receiver::smpLinearRepeat, uv, dx.xz / sharp_side, dy.xz / sharp_side);
        let arrived = deep_snow_glow.SampleGrad(tw_receiver::smpLinearRepeat, uv, dx.xz / sharp_side, dy.xz / sharp_side).rgb;
        over = lerp(over, mesh_slope - under + detail.xy, sharp);
        glow = lerp(glow, arrived, sharp);
        sun_open = lerp(sun_open, min(sun_open, light.r), sharp);
        sky_open = lerp(sky_open, min(sky_open, light.a), sharp);
        rough = detail.w * sharp;
        if (detail.z > 0.002) { o.melt = weather_melt_curves(detail.z) * sharp; }
    }
    // Less sun as in any shadow, and where a body stands close also less sky.
    let blob = snow_blobs(world);
    sun_open *= 1.0 - blob;
    glow *= 1.0 - blob;
    sky_open *= 1.0 - 0.35 * blob;
    let up = snow_normal(under + over + drift);
    o.normal = up;
    snow_arrives(o, world, place, dx, dy, up, sun_open, sky_open, glow, rough, sun, deep_snow_params.look.xy);
    return o;
}

// How far the crust stands in for Fluid Ninja's small tile, like a detail texture.
float snow_crust_near(float3 world) { return 1.0 - smoothstep(5.0, 15.0, distance(camera.camera_pos_time.xyz, world) / deep_snow_params.window.w); }

// ground.mjs: what of the sun and the sky this spot sends on. Everything in metres but `world`.
void snow_arrives(inout DeepSnowShading o, float3 world, float3 place, float3 dx, float3 dy, float3 up, float sun_open, float sky_open,
    float3 glow, float rough, float3 map_sun, float2 look) {
    let eye = (camera.camera_pos_time.xyz - world) / deep_snow_params.window.w;
    let far = length(eye);
    let view = eye / max(far, 1e-4);
    var fine = up;
    if (ENABLE_SNOW_CRUST) {
        let crust = snow_crust(place, dx, dy, up, rough, far);
        fine = normalize(lerp(crust.xyz, up, o.melt.x));
        o.pits = lerp(crust.w, 1.0, o.melt.x);
        o.normal = fine;
    } else if (ENABLE_SNOW_BAKED) {
        let share = snow_crust_near(world) * (1.0 - o.melt.x);
        [branch] if (share > 0.0) {
            let crust = snow_crust_baked(place, dx, dy, up, rough, far);
            fine = normalize(lerp(up, crust.xyz, share));
            o.pits = lerp(1.0, crust.w, share);
        }
    }
    // The low sun never reaches the bottom of a deep hollow.
    let open = sun_open * smoothstep(0.10, 0.30, sky_open);
    let lands = max(dot(fine, map_sun), 0.0) * open;
    // What soaks through to the shaded side has lost its red on the way.
    let soaked = glow * lerp(float3(0.60, 0.78, 1.38), float3(1.0), min(1.0, open * 2.0));
    o.sun = lerp(float3(lands), soaked, float3(0.50, 0.56, 0.64));
    // Light bounces between snow walls many times. Each bounce loses a little red first.
    let keeps = float3(0.68, 0.80, 0.91);
    o.open = float3(sky_open) / (float3(1.0) - keeps * (1.0 - sky_open));
    // Down in a hollow the warm horizon is hidden, and only the blue overhead is left.
    o.sky = snow_skylight(normalize(lerp(float3(0.0, 1.0, 0.0), fine, smoothstep(0.15, 0.85, sky_open)))) * o.open;
    var sun = map_sun;
    if (ENABLE_RUNTIME_CELESTIAL && lighting_settings.runtime_sun_radiance.w >= 0.5) { sun = normalize(lighting_settings.runtime_sun_direction.xyz); }
    // Snow throws light onward, so it brightens as you look toward the sun.
    o.sun *= lerp(1.0, 0.90 + 1.25 * pow(max(0.0, dot(-view, sun)), 4.0), look.x);
    if (look.y > 0.0 && sun.y > 0.0) {
        o.glint = deep_snow_glints(place.xz, dx.xz, dy.xz, up, view, sun, far) * (look.y * open);
    }
}

// Flat snow while it snows (r_snowGround, and the map's own snow): the same light, without tracks. ground: the map's
// normal; snow: with what has melted. dx, dy: how far apart the pixels lie, units. amount: how much of the surface is snow.
DeepSnowShading flat_snow_shading(float3 world, float3 ground, float3 snow, float3 dx, float3 dy, float amount) {
    let look = weather_surface.snow_look;
    let travel = weather_surface.sun_direction.xyz;
    let sun = -travel / max(length(travel), 1e-4);
    let up = normalize(snow);
    DeepSnowShading o = snow_unlit(up);
    o.flat_sun = max(dot(normalize(ground), sun), 0.0);
    let eye = (camera.camera_pos_time.xyz - world) / look.w;
    let far = length(eye);
    let view = eye / max(far, 1e-4);
    var fine = up;
    if (ENABLE_SNOW_CRUST) {
        let crust = snow_crust(world / look.w, dx / look.w, dy / look.w, up, 0.0, far);
        fine = crust.xyz;
        o.pits = crust.w;
        o.normal = fine;
    }
    o.sun = lerp(float3(max(dot(fine, sun), 0.0)), float3(o.flat_sun), float3(0.50, 0.56, 0.64))
        * lerp(1.0, 0.90 + 1.25 * pow(max(0.0, dot(-view, sun)), 4.0), look.x);
    o.sky = snow_skylight(fine);
    o.blue = look.x;
    o.amount = amount;
    if (look.y > 0.0 && sun.y > 0.0) { o.glint = deep_snow_glints(world.xz / look.w, dx.xz / look.w, dy.xz / look.w, up, view, sun, far) * look.y; }
    return o;
}
