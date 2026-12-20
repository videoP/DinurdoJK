// Shared model family: misc_model_static impostors (cgame/static_impostor.rs bakes them with crate::impostor;
// renderer/models/static_impostors.rs draws them, one instance per placement).
//
// A port of boimp (github.com/robtfm/boimp, MIT/Apache-2.0) for its spherical grid, as reef.wgsl's coral
// impostors port the hemispherical one: vertex.wgsl (a camera-facing quad over the bounding sphere, pushed to the
// sphere's front plane along the eye ray), bindings.wgsl (sample_positions_from_camera_dir, oct_sample_positions,
// oct_sample_weights, oct_mode_normal_from_uv, sample_uvs_unbounded and sample_tile_material's depth step) and
// shared.wgsl (weighted_props). Differences: the atlases are filtered RGBA8 arrays (boimp point-loads packed
// texels), the eye ray is taken into model space through the placement's rotation and scale (boimp undoes the
// rotation only), the cut is coverage 0.5 like the masked MD3 surfaces (boimp discards below 0.01), and the
// shading is the MD3 surfaces' own (`model_surface_color`: classic light grid per pixel from the baked normal,
// fog, wetness, Tidewater) instead of Bevy's PBR.

static const float IMP_VIEWS = 16.0;   // static_impostor.rs PARAMS.views
static const float IMP_PAD = 1.04;     // PARAMS.pad
static const float IMP_TILE = 32.0;    // PARAMS.tile
static const uint IMP_MIPS = 4u;       // PARAMS.mips
static const uint IMP_STRIDE = 9u;     // crate::impostor::outline_stride

[[vk::binding(5, 1)]] Texture2DArray<float4> impostor_albedo : register(t5, space1);
[[vk::binding(6, 1)]] Texture2DArray<float4> impostor_normal : register(t6, space1);
// crate::impostor::outlines per layer (static_impostors.rs): the fitted cards.
[[vk::binding(7, 1)]] StructuredBuffer<float4> impostor_outline : register(t7, space1);

// renderer/models/static_impostors.rs GpuInstance.
struct ImpostorIn {
    [[vk::location(0)]] float4 centre_radius : TEXCOORD0;   // bake centre (world), bounding radius (model units)
    [[vk::location(1)]] float4 axis0 : TEXCOORD1;           // model-to-world columns; axis0.w: atlas layer
    [[vk::location(2)]] float4 axis1 : TEXCOORD2;           // axis1.w: 1 = JK2 encoded entity light
    [[vk::location(3)]] float4 axis2 : TEXCOORD3;           // axis2.w: render height in pixels
    [[vk::location(4)]] float4 ambient : TEXCOORD4;         // classic light, 0..255; .w: direction.x
    [[vk::location(5)]] float4 directed : TEXCOORD5;        // .w: direction.y
    [[vk::location(6)]] float4 sun_directed : TEXCOORD6;    // .w: direction.z
    [[vk::location(7)]] float4 sun_direction : TEXCOORD7;
};

struct ImpostorOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float3 world_position : TEXCOORD0;
    // Model space, relative to the bake centre: the quad point (interpolated) and the eye (constant).
    [[vk::location(1)]] float3 object_position : TEXCOORD1;
    // .w: the bounding radius (model units).
    [[vk::location(2)]] nointerpolation float4 object_eye : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float4 axis0 : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float4 axis1 : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float4 axis2 : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float4 ambient : TEXCOORD6;
    [[vk::location(7)]] nointerpolation float4 directed : TEXCOORD7;
    [[vk::location(8)]] nointerpolation float4 sun_directed : TEXCOORD8;
    [[vk::location(9)]] nointerpolation float4 sun_direction : TEXCOORD9;
    // The quad across its 2R span (-0.5..0.5): its screen gradients pick the atlas mip.
    [[vk::location(10)]] float2 quad : TEXCOORD10;
    // Per placement, from vs_impostor (constant over the quad): the three views (grid cells t0, t1 in tiles, t2 in
    // blend.xy) and boimp's two blend factors (blend.z = a vs b, blend.w = a+b vs c). The views' directions stay
    // per pixel: wgpu allows 15-16 inter-stage variables and this struct is at 13.
    [[vk::location(11)]] nointerpolation float4 tiles : TEXCOORD11;
    [[vk::location(12)]] nointerpolation float4 blend : TEXCOORD12;
};

// World offset to model space: the columns are orthogonal (rotation times per-axis scale).
float3 impostor_to_object(float3 w, float3 a0, float3 a1, float3 a2) {
    return float3(dot(w, a0) / dot(a0, a0), dot(w, a1) / dot(a1, a1), dot(w, a2) / dot(a2, a2));
}

[shader("vertex")]
ImpostorOut vs_impostor(ImpostorIn input, uint vi : SV_VertexID) {
    ImpostorOut o;
    let centre = input.centre_radius.xyz;
    let scale = max(length(input.axis0.xyz), max(length(input.axis1.xyz), length(input.axis2.xyz)));
    let R = input.centre_radius.w * IMP_PAD * scale;
    let eye = camera.camera_pos_time.xyz;
    let back = normalize(eye - centre);
    let side = abs(back.y) > 0.99 ? float3(0.0, 0.0, 1.0) : float3(0.0, 1.0, 0.0);
    let right = normalize(cross(side, back));
    let up = cross(back, right);
    let eyeO = impostor_to_object(eye - centre, input.axis0.xyz, input.axis1.xyz, input.axis2.xyz);
    o.object_eye = float4(eyeO, input.centre_radius.w);
    // The view selection depends only on the eye direction to the centre: once per placement, not per pixel.
    let grid = impostor_grid(normalize(eyeO));
    let t0 = clamp(floor(grid), float2(0.0), float2(IMP_VIEWS - 2.0));
    let f = clamp(grid - t0, float2(0.0), float2(1.0));
    let w = impostor_weights(f);
    let t1 = t0 + (f.x >= f.y ? float2(1.0, 0.0) : float2(0.0, 1.0));
    let t2 = t0 + float2(1.0, 1.0);
    let wab = w.x / max(w.x + w.y, 1e-4);
    let s2 = (w.x + w.y) / (w.x + w.y + w.z);
    o.tiles = float4(t0, t1);
    o.blend = float4(t2, wab, s2);
    // The fitted card: corner vi of the octagon around everything the blended views can show.
    ImpostorCard card;
    card.lo = float4(-1e9); card.hi = float4(-1e9); card.square = false;
    let D = distance(eye, centre);
    let layer = uint(input.axis0.w + 0.5);
    let mip = impostor_card_mip(D, R, input.axis2.w);
    let RO = input.centre_radius.w * IMP_PAD;
    if (wab > 0.0 && s2 > 0.0) { impostor_card_view(card, t0, layer, mip, RO, input, eye, centre, back, right, up, R, D); }
    if (wab < 1.0 && s2 > 0.0) { impostor_card_view(card, t1, layer, mip, RO, input, eye, centre, back, right, up, R, D); }
    if (s2 < 1.0) { impostor_card_view(card, t2, layer, mip, RO, input, eye, centre, back, right, up, R, D); }
    let corner = impostor_card_corner(card, vi);
    let p = centre + (right * corner.x + up * corner.y) * R;
    let ray = normalize(eye - p);
    // boimp keeps the point in front of the camera's near plane; here 8 units (a fifth of a metre) short of the eye.
    let t = min(dot(centre + back * R - p, back) / dot(ray, back), max(length(eye - p) - 8.0, 0.0));
    let front = p + ray * t;
    o.clip_position = mul(camera.view_proj, float4(front, 1.0));
    o.world_position = front;
    o.object_position = impostor_to_object(front - centre, input.axis0.xyz, input.axis1.xyz, input.axis2.xyz);
    o.axis0 = input.axis0; o.axis1 = input.axis1; o.axis2 = input.axis2;
    o.ambient = input.ambient; o.directed = input.directed;
    o.sun_directed = input.sun_directed; o.sun_direction = input.sun_direction;
    o.quad = corner * 0.5;
    return o;
}

// The fitted card (instead of boimp's full square; after the cutout card of Unreal's ImpostorBaker, kept per view
// and mip so it stays exact), as reef.wgsl's coral cards. A pixel survives impostor_surface only where some
// blended view's uv2 (the eye ray's point at the baked depth, projected along the view) reads coverage, so the eye
// ray passes through that view's prism: its covered outline (crate::impostor::outlines, at the mip the fetches can
// reach) extruded over its depth range. Each prism's 16 corners are projected from the eye onto the card's plane
// and bounded along eight directions (k * 45 degrees in right/up); the octagon of those supports, clipped to
// boimp's square, is the card. Too close to project (a corner near or behind the eye's plane) keeps the square.
struct ImpostorCard { float4 lo; float4 hi; bool square; };

// The coarsest mip any of the card's fetches can use: the card's smallest screen scale is at least
// f * D / (D^2 + 2 R^2) (f: pixels per unit at unit depth), the quad spans one tile over 2R; +1 for trilinear.
uint impostor_card_mip(float D, float R, float height) {
    let ry = float3(mul(camera.view_proj, float4(1.0, 0.0, 0.0, 0.0)).y, mul(camera.view_proj, float4(0.0, 1.0, 0.0, 0.0)).y, mul(camera.view_proj, float4(0.0, 0.0, 1.0, 0.0)).y);
    let rw = float3(mul(camera.view_proj, float4(1.0, 0.0, 0.0, 0.0)).w, mul(camera.view_proj, float4(0.0, 1.0, 0.0, 0.0)).w, mul(camera.view_proj, float4(0.0, 0.0, 1.0, 0.0)).w);
    let f = 0.5 * height * length(ry) / max(length(rw), 1e-12);
    if (f <= 0.0) { return IMP_MIPS - 1u; }
    let lod = log2(IMP_TILE * (D * D + 2.0 * R * R) / max(2.0 * R * f * D, 1e-12));
    return uint(clamp(ceil(lod + 0.1), 0.0, float(IMP_MIPS - 1u)));
}

// Corner i of the octagon with supports h (lines i and i + 1, directions i * 45 degrees).
float2 impostor_oct_corner(float h[8], uint i) {
    let a = float(i) * 0.7853981634;
    let b = a + 0.7853981634;
    let hi = h[i & 7u];
    let hj = h[(i + 1u) & 7u];
    return float2(hi * sin(b) - hj * sin(a), hj * cos(a) - hi * cos(b)) * 1.4142135624;
}

void impostor_card_view(inout ImpostorCard card, float2 tile, uint layer, uint mip, float RO, ImpostorIn input,
    float3 eye, float3 centre, float3 back, float3 right, float3 up, float R, float D) {
    let view = (layer * uint(IMP_VIEWS * IMP_VIEWS) + uint(tile.y) * uint(IMP_VIEWS) + uint(tile.x)) * IMP_STRIDE;
    let s0 = impostor_outline[view + mip * 2u];
    let s1 = impostor_outline[view + mip * 2u + 1u];
    if (s0.x + s1.x < 0.0) { return; }
    let zr = impostor_outline[view + IMP_STRIDE - 1u];
    float h[8] = { s0.x, s0.y, s0.z, s0.w, s1.x, s1.y, s1.z, s1.w };
    let n = impostor_view_normal(tile);
    let upHint = abs(n.y) > 0.99 ? float3(0.0, 0.0, 1.0) : float3(0.0, 1.0, 0.0);
    let r = normalize(cross(upHint, n));
    let u = cross(r, n);
    for (uint i = 0u; i < 8u; i++) {
        let c = impostor_oct_corner(h, i);
        for (uint k = 0u; k < 2u; k++) {
            let P = (r * c.x + u * c.y + n * (k == 1u ? zr.y : zr.x)) * RO;
            let Pw = centre + input.axis0.xyz * P.x + input.axis1.xyz * P.y + input.axis2.xyz * P.z;
            let along = dot(eye - Pw, back);
            if (along < 0.05 * D) { card.square = true; return; }
            let Q = eye + (Pw - eye) * (D / along) - centre;
            let x = dot(Q, right) / R;
            let y = dot(Q, up) / R;
            let s = float4(x, (x + y) * 0.7071067812, y, (y - x) * 0.7071067812);
            card.lo = max(card.lo, s);
            card.hi = max(card.hi, -s);
        }
    }
}

float2 impostor_card_corner(ImpostorCard card, uint vi) {
    let limit = float4(1.0, 1.4142135624, 1.0, 1.4142135624);
    var lo = card.square ? limit : card.lo;
    var hi = card.square ? limit : card.hi;
    // Nothing covered in any blended view: a point (impostor_surface would discard every pixel).
    if (lo.x + hi.x < 0.0) { return float2(0.0); }
    lo = min(lo, limit);
    hi = min(hi, limit);
    float h[8] = { lo.x, lo.y, lo.z, lo.w, hi.x, hi.y, hi.z, hi.w };
    // No line beyond its neighbours' corner, so consecutive corners outline the octagon.
    for (int it = 0; it < 2; it++) {
        for (uint i = 0u; i < 8u; i++) { h[i] = min(h[i], (h[(i + 7u) & 7u] + h[(i + 1u) & 7u]) * 0.7071067812); }
    }
    return impostor_oct_corner(h, vi & 7u);
}

// crate::impostor view_basis for the spherical grid: the view direction of grid cell `tile`.
float3 impostor_view_normal(float2 tile) {
    let g = tile / (IMP_VIEWS - 1.0);
    let x = g.x * 2.0 - 1.0;
    let z = g.y * 2.0 - 1.0;
    let y = 1.0 - abs(x) - abs(z);
    let folded = float3((x >= 0.0 ? 1.0 : -1.0) * (1.0 - abs(z)), y, (z >= 0.0 ? 1.0 : -1.0) * (1.0 - abs(x)));
    return normalize(y < 0.0 ? folded : float3(x, y, z));
}

// crate::impostor nearest_view without the rounding: continuous grid coordinates of a model-space direction.
float2 impostor_grid(float3 d) {
    let o = d / (abs(d.x) + abs(d.y) + abs(d.z));
    let folded = float2((o.x >= 0.0 ? 1.0 : -1.0) * (1.0 - abs(o.z)), (o.z >= 0.0 ? 1.0 : -1.0) * (1.0 - abs(o.x)));
    let xz = o.y < 0.0 ? folded : o.xz;
    return (xz + 1.0) * 0.5 * (IMP_VIEWS - 1.0);
}

float3 impostor_weights(float2 f) {
    let r = float3(1.0 - max(f.x, f.y), abs(f.x - f.y), min(f.x, f.y));
    return r / (r.x + r.y + r.z);
}

// One view's hit: its atlas coordinate and whether it lands inside the view.
struct ImpostorHit { float3 at; bool inside; };

// One view: where the eye ray crosses the view's plane through the centre, moved by the baked depth toward the
// plane at +R; uv outside the view is empty (boimp's tile bounds). Only the depth is fetched here; albedo and
// normal by the caller (the normal after the coverage cut).
ImpostorHit impostor_hit(float2 tile, float3 eyeO, float3 rayO, float R, float layer, float2 gx, float2 gy) {
    let n = impostor_view_normal(tile);
    let upHint = abs(n.y) > 0.99 ? float3(0.0, 0.0, 1.0) : float3(0.0, 1.0, 0.0);
    let r = normalize(cross(upHint, n));
    let u = cross(r, n);
    let along = dot(rayO, n);
    let hit = eyeO + rayO * (dot(-eyeO, n) / along);
    let hitF = eyeO + rayO * (dot(n * R - eyeO, n) / along) - n * R;
    let uv = float2(dot(hit, r), dot(hit, u)) / (2.0 * R) + 0.5;
    let uvF = float2(dot(hitF, r), dot(hitF, u)) / (2.0 * R) + 0.5;
    let edge = 0.5 / IMP_TILE;
    let depth = impostor_normal.SampleGrad(base_sampler, float3((tile + clamp(uv, float2(edge), float2(1.0 - edge))) / IMP_VIEWS, layer), gx, gy).a * 2.0 - 1.0;
    let uv2 = uv + depth * (uvF - uv);
    ImpostorHit h;
    h.at = float3((tile + clamp(uv2, float2(edge), float2(1.0 - edge))) / IMP_VIEWS, layer);
    h.inside = all(uv2 >= float2(0.0)) && all(uv2 <= float2(1.0)) && along < 0.0;
    return h;
}

float4 impostor_albedo_at(ImpostorHit h, float2 gx, float2 gy) {
    return h.inside ? impostor_albedo.SampleGrad(base_sampler, h.at, gx, gy) : float4(0.0);
}

float3 impostor_normal_at(ImpostorHit h, float2 gx, float2 gy) {
    return h.inside ? impostor_normal.SampleGrad(base_sampler, h.at, gx, gy).rgb * 2.0 - 1.0 : float3(0.0, 1.0, 0.0);
}

// The three views around the eye direction, blended (boimp weighted_props, as two blends: a and b by blend.z,
// then that and c by blend.w); discards below coverage 0.5. Returns the world normal in `world_normal`. A view
// whose weight in the result is exactly zero is not fetched (its terms are multiplied by zero), and the normals
// are fetched only after the cut: the same result with fewer fetches.
float4 impostor_surface(ImpostorOut input, out float3 world_normal) {
    let R = input.object_eye.w * IMP_PAD;
    let eyeO = input.object_eye.xyz;
    let rayO = input.object_position - eyeO;
    let layer = input.axis0.w;
    let gx = ddx(input.quad) / IMP_VIEWS;
    let gy = ddy(input.quad) / IMP_VIEWS;
    let wab = input.blend.z;
    let s2 = input.blend.w;
    ImpostorHit ha, hb, hc;
    ha.inside = false; hb.inside = false; hc.inside = false;
    ha.at = float3(0.0); hb.at = float3(0.0); hc.at = float3(0.0);
    float4 a = float4(0.0), b = float4(0.0), c = float4(0.0);
    if (wab > 0.0 && s2 > 0.0) { ha = impostor_hit(input.tiles.xy, eyeO, rayO, R, layer, gx, gy); a = impostor_albedo_at(ha, gx, gy); }
    if (wab < 1.0 && s2 > 0.0) { hb = impostor_hit(input.tiles.zw, eyeO, rayO, R, layer, gx, gy); b = impostor_albedo_at(hb, gx, gy); }
    if (s2 < 1.0) { hc = impostor_hit(input.blend.xy, eyeO, rayO, R, layer, gx, gy); c = impostor_albedo_at(hc, gx, gy); }
    let ra = a.a * wab;
    let rb = b.a * (1.0 - wab);
    let t1 = ra + rb;
    float ka = 0.0, kb = 0.0;
    float4 ab = float4(0.0);
    if (t1 > 0.0) { ka = ra / t1; kb = rb / t1; ab = float4(a.rgb * ka + b.rgb * kb, a.a * wab + b.a * (1.0 - wab)); }
    let r1 = ab.a * s2;
    let rc = c.a * (1.0 - s2);
    let t2 = r1 + rc;
    if (t2 <= 0.0) { discard; }
    let k1 = r1 / t2;
    let kc = rc / t2;
    if (ab.a * s2 + c.a * (1.0 - s2) < 0.5) { discard; }
    float3 nab = float3(0.0, 1.0, 0.0);
    if (t1 > 0.0) {
        float3 n = float3(0.0);
        if (ka > 0.0) { n += impostor_normal_at(ha, gx, gy) * ka; }
        if (kb > 0.0) { n += impostor_normal_at(hb, gx, gy) * kb; }
        nab = n * rsqrt(max(dot(n, n), 1e-10));
    }
    float3 nn = nab * k1;
    if (kc > 0.0) { nn += impostor_normal_at(hc, gx, gy) * kc; }
    let local = nn * rsqrt(max(dot(nn, nn), 1e-10));
    // Normals take the inverse transpose: the columns over their squared lengths.
    let n = local.x * input.axis0.xyz / dot(input.axis0.xyz, input.axis0.xyz)
        + local.y * input.axis1.xyz / dot(input.axis1.xyz, input.axis1.xyz)
        + local.z * input.axis2.xyz / dot(input.axis2.xyz, input.axis2.xyz);
    world_normal = normalize(n);
    return float4(ab.rgb * k1 + c.rgb * kc, 1.0);
}

// renderer/models/types.rs classic_vertex_illumination, per pixel from the baked normal.
float3 impostor_classic_light(ImpostorOut input, float3 n) {
    let direction = float3(input.ambient.w, input.directed.w, input.sun_directed.w);
    let incoming = max(dot(n, direction), 0.0);
    let sun_incoming = max(dot(n, input.sun_direction.xyz), 0.0);
    let value = clamp(input.ambient.rgb + incoming * input.directed.rgb + sun_incoming * input.sun_directed.rgb, float3(0.0), float3(255.0)) / 255.0;
    if (input.axis1.w > 0.5) {
        return select(value <= float3(0.04045), value / 12.92, pow((value + float3(0.055)) / 1.055, float3(2.4)));
    }
    return value;
}

[shader("fragment")]
float4 fs_impostor(ImpostorOut input) : SV_Target0 {
    float3 n;
    let albedo = impostor_surface(input, n);
    // The masked MD3 surface path (masked_color) with the impostor's albedo, normal and per-pixel classic light.
    VertexOut v;
    v.clip_position = input.clip_position;
#if DJK_ENABLE_TIDEWATER_LIGHTING
    v.tw_excluded = 0u;
#endif
    v.uv = float2(0.0);
    v.normal = n;
    v.color = float4(impostor_classic_light(input, n), 1.0);
    v.world_position = input.world_position;
    v.water_wetness = 0.0;
    v.legacy_blob = 0.0;
    v.predator_local = input.world_position;
    v.predator_grid = float2(60.0, 65.0);
    return model_capture_alpha(model_surface_color(v, float4(albedo.rgb, 1.0)));
}

[shader("fragment")]
PrepassOut fs_impostor_prepass(ImpostorOut input) {
    float3 n;
    impostor_surface(input, n);
    return prepass_output(input.world_position, n, -1.0);
}
