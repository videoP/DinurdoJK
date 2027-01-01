// Deep snow (`q3map_dinurdoSnowDepth`): the world shaders' side of the tracks in renderer/deep_snow.rs. Around the
// player a CDLOD grid follows the track map (Tidewater's, as on the ocean: each level slides into the next, so none
// pops); beyond it the raised ground is the map's own mesh. Reading and light after wobble-fx's reading.mjs and
// ground.mjs (MIT, (c) 2026 dxu; renderer/deep_snow/LICENSE-wobble-fx.txt), put on the map's texture and baked light.
#ifndef DJK_ENABLE_DEEP_SNOW
#define DJK_ENABLE_DEEP_SNOW false
#endif
static const bool ENABLE_DEEP_SNOW = DJK_ENABLE_DEEP_SNOW;
static const uint MATERIAL_FLAG_DEEP_SNOW = 0x80000000u;

struct DeepSnowParams {
    float4 window; // middle x, z (units), half width (units), units per metre
    float4 map;    // cells across, units per cell, 1 = tracks are kept, sun's share of the daylight
    float4 sun;    // toward the sun; w: 1 while it snows
    float4 eye;    // metres: x, height over the ground, z; w: height of that ground
    float4 levels[5]; // where a level starts to slide, 1 / how long it takes, metres between corners
};
// r: height of the snow in metres, g: without the tracks.
[[vk::binding(45, 3)]] Texture2D<float4> deep_snow_heights : register(t45, space3);
// Slope the tracks added, packed, loose.
[[vk::binding(46, 3)]] Texture2D<float4> deep_snow_detail : register(t46, space3);
// How much sun is open, snow in its way, height of the shade, how much sky is seen.
[[vk::binding(47, 3)]] Texture2D<float4> deep_snow_light : register(t47, space3);
[[vk::binding(48, 3)]] Texture2D<float4> deep_snow_glow : register(t48, space3);
[[vk::binding(49, 3)]] ConstantBuffer<DeepSnowParams> deep_snow_params : register(b49, space3);

// The map's own corners of each raised triangle, so that the grid looks exactly like the ground it stands for.
struct DeepSnowCorner {
    float4 position; // w: baked ambient occlusion
    float4 uv;       // texture, lightmap
    float4 color;
    float4 normal;
};
struct DeepSnowTriangle {
    DeepSnowCorner corners[3];
    uint4 info; // world batch, BSP surface
};
// Which triangle lies under a cell, from 1.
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
// Past this the map's own mesh shows.
static const float DEEP_SNOW_END = 0.94;

// Heights at a place in metres on one level of the map, between its cells. z: 0 where there is no snow.
// Bilinear by hand: a spot without snow must not pull its neighbours down.
float3 deep_snow_read(float2 p, int level) {
    let n = int(deep_snow_params.map.x) >> level;
    let at = p * deep_snow_params.window.w / (deep_snow_params.map.y * float(1 << level)) - 0.5;
    let c = int2(floor(at));
    let f = at - float2(c);
    float3 sum = float3(0.0);
    for (int i = 0; i < 4; i++) {
        let step = int2(i & 1, i >> 1);
        let h = deep_snow_heights.Load(int3(((c + step) % n + n) % n, level)).rg;
        let share = (step.x == 1 ? f.x : 1.0 - f.x) * (step.y == 1 ? f.y : 1.0 - f.y);
        if (h.x > -5000.0) { sum += float3(h, 1.0) * share; }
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
        if (next.z > 0.5 && l == int(first)) { h = lerp(h, next.xy, frac(first)); }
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

// The map's mesh gives way where the grid stands for it. Another floor's snow may lie over or under this one; the
// map holds only one.
bool deep_snow_hidden(float3 world, uint material_word, bool main_view) {
    if (!deep_snow_material(material_word) || !main_view || deep_snow_edge(world.xz) >= DEEP_SNOW_END) { return false; }
    if (deep_snow_under(world.xz) == 0u) { return false; }
    let n = int(deep_snow_params.map.x);
    let base = deep_snow_heights.Load(int3((int2(floor(world.xz / deep_snow_params.map.y)) % n + n) % n, 0)).g;
    return abs(base - world.y / deep_snow_params.window.w) < 0.25;
}

// Turns a spot on the grid into the same spot of the map's mesh. False where that is not this batch's.
bool deep_snow_surface(inout VertexOut spot) {
    let batch = spot.shell_kind - 1u;
    spot.shell_kind = 0u;
    let id = deep_snow_under(spot.world_position.xz);
    if (id == 0u || deep_snow_edge(spot.world_position.xz) >= DEEP_SNOW_END || !deep_snow_material(material_flags_w())) { return false; }
    let t = deep_snow_triangles[id - 1u];
    if (t.info.x != batch) { return false; }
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

struct DeepSnowShading { float3 normal; float3 light; };

// The track's slope laid over the ground's, and how much of the light on flat snow reaches it.
DeepSnowShading deep_snow_shading(float3 world, float3 ground_normal, bool on_grid) {
    DeepSnowShading o;
    let ground = normalize(ground_normal);
    o.normal = ground;
    o.light = float3(1.0);
    let uv = world.xz / (deep_snow_params.map.x * deep_snow_params.map.y);
    let dx = ddx(uv);
    let dy = ddy(uv);
    let share = deep_snow_sharpness(world.xz);
    if (share <= 0.0 || ground.y < 0.3) { return o; }
    if (!on_grid) { return o; }
    let detail = deep_snow_detail.SampleGrad(tw_receiver::smpAnisoRepeat, uv, dx, dy);
    let slope = -ground.xz / ground.y + detail.xy * share;
    o.normal = normalize(float3(-slope.x, 1.0, -slope.y));
    // ground.mjs, against the same terms for untouched snow.
    let light = deep_snow_light.SampleGrad(tw_receiver::smpLinearRepeat, uv, dx, dy);
    let glow = deep_snow_glow.SampleGrad(tw_receiver::smpLinearRepeat, uv, dx, dy).rgb;
    // Light bounces between snow walls many times. Each bounce loses a little red first.
    let keeps = float3(0.68, 0.80, 0.91);
    let from_sky = float3(light.a) / (float3(1.0) - keeps * (1.0 - light.a));
    float3 from_sun = from_sky;
    let sun = deep_snow_params.sun.xyz;
    let flat_sun = max(dot(ground, sun), 0.0);
    if (flat_sun > 0.02) {
        // The low sun never reaches the bottom of a deep hollow.
        let open = light.r * smoothstep(0.10, 0.30, light.a);
        let lands = max(dot(o.normal, sun), 0.0) * open;
        // What soaks through to the shaded side has lost its red on the way.
        let soaked = glow * lerp(float3(0.60, 0.78, 1.38), float3(1.0), min(1.0, open * 2.0));
        from_sun = lerp(float3(lands / flat_sun), soaked / max(sun.y, 0.02), float3(0.50, 0.56, 0.64));
    }
    o.light = lerp(float3(1.0), lerp(from_sky, from_sun, deep_snow_params.map.w), share);
    return o;
}
