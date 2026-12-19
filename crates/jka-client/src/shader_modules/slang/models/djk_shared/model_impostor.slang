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

[[vk::binding(5, 1)]] Texture2DArray<float4> impostor_albedo : register(t5, space1);
[[vk::binding(6, 1)]] Texture2DArray<float4> impostor_normal : register(t6, space1);

// renderer/models/static_impostors.rs GpuInstance.
struct ImpostorIn {
    [[vk::location(0)]] float4 centre_radius : TEXCOORD0;   // bake centre (world), bounding radius (model units)
    [[vk::location(1)]] float4 axis0 : TEXCOORD1;           // model-to-world columns; axis0.w: atlas layer
    [[vk::location(2)]] float4 axis1 : TEXCOORD2;           // axis1.w: 1 = JK2 encoded entity light
    [[vk::location(3)]] float4 axis2 : TEXCOORD3;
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
    [[vk::location(2)]] nointerpolation float3 object_eye : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float4 axis0 : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float4 axis1 : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float4 axis2 : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float4 ambient : TEXCOORD6;
    [[vk::location(7)]] nointerpolation float4 directed : TEXCOORD7;
    [[vk::location(8)]] nointerpolation float4 sun_directed : TEXCOORD8;
    [[vk::location(9)]] nointerpolation float4 sun_direction : TEXCOORD9;
    [[vk::location(10)]] nointerpolation float radius : TEXCOORD10;
    // The quad across its 2R span (-0.5..0.5): its screen gradients pick the atlas mip.
    [[vk::location(11)]] float2 quad : TEXCOORD11;
};

// World offset to model space: the columns are orthogonal (rotation times per-axis scale).
float3 impostor_to_object(float3 w, float3 a0, float3 a1, float3 a2) {
    return float3(dot(w, a0) / dot(a0, a0), dot(w, a1) / dot(a1, a1), dot(w, a2) / dot(a2, a2));
}

[shader("vertex")]
ImpostorOut vs_impostor(ImpostorIn input, uint vi : SV_VertexID) {
    ImpostorOut o;
    let corner = float2(float((0x16u >> vi) & 1u), float((0x34u >> vi) & 1u)) * 2.0 - 1.0;
    let centre = input.centre_radius.xyz;
    let scale = max(length(input.axis0.xyz), max(length(input.axis1.xyz), length(input.axis2.xyz)));
    let R = input.centre_radius.w * IMP_PAD * scale;
    let eye = camera.camera_pos_time.xyz;
    let back = normalize(eye - centre);
    let side = abs(back.y) > 0.99 ? float3(0.0, 0.0, 1.0) : float3(0.0, 1.0, 0.0);
    let right = normalize(cross(side, back));
    let up = cross(back, right);
    let p = centre + (right * corner.x + up * corner.y) * R;
    let ray = normalize(eye - p);
    // boimp keeps the point in front of the camera's near plane; here 8 units (a fifth of a metre) short of the eye.
    let t = min(dot(centre + back * R - p, back) / dot(ray, back), max(length(eye - p) - 8.0, 0.0));
    let front = p + ray * t;
    o.clip_position = mul(camera.view_proj, float4(front, 1.0));
    o.world_position = front;
    o.object_position = impostor_to_object(front - centre, input.axis0.xyz, input.axis1.xyz, input.axis2.xyz);
    o.object_eye = impostor_to_object(eye - centre, input.axis0.xyz, input.axis1.xyz, input.axis2.xyz);
    o.axis0 = input.axis0; o.axis1 = input.axis1; o.axis2 = input.axis2;
    o.ambient = input.ambient; o.directed = input.directed;
    o.sun_directed = input.sun_directed; o.sun_direction = input.sun_direction;
    o.radius = input.centre_radius.w;
    o.quad = corner * 0.5;
    return o;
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

struct ImpostorSample { float4 albedo; float3 normal; };

// One view: where the eye ray crosses the view's plane through the centre, moved by the baked depth toward the
// plane at +R; uv outside the view is empty (boimp's tile bounds).
ImpostorSample impostor_tile(float2 tile, float3 eyeO, float3 rayO, float R, float layer, float2 gx, float2 gy) {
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
    let at = float3((tile + clamp(uv2, float2(edge), float2(1.0 - edge))) / IMP_VIEWS, layer);
    let inside = all(uv2 >= float2(0.0)) && all(uv2 <= float2(1.0)) && along < 0.0;
    ImpostorSample s;
    s.albedo = inside ? impostor_albedo.SampleGrad(base_sampler, at, gx, gy) : float4(0.0);
    s.normal = inside ? impostor_normal.SampleGrad(base_sampler, at, gx, gy).rgb * 2.0 - 1.0 : float3(0.0, 1.0, 0.0);
    return s;
}

// boimp weighted_props: colour and normal weighted by coverage, coverage by the view weight.
ImpostorSample impostor_blend(ImpostorSample a, ImpostorSample b, float wa) {
    ImpostorSample o;
    o.albedo = float4(0.0);
    o.normal = float3(0.0, 1.0, 0.0);
    let ra = a.albedo.a * wa;
    let rb = b.albedo.a * (1.0 - wa);
    let total = ra + rb;
    if (total <= 0.0) { return o; }
    let ka = ra / total;
    let kb = rb / total;
    o.albedo = float4(a.albedo.rgb * ka + b.albedo.rgb * kb, a.albedo.a * wa + b.albedo.a * (1.0 - wa));
    let n = a.normal * ka + b.normal * kb;
    o.normal = n * rsqrt(max(dot(n, n), 1e-10));
    return o;
}

// The three views around the eye direction, blended; discards below coverage 0.5. Returns the world normal in
// `world_normal`.
float4 impostor_surface(ImpostorOut input, out float3 world_normal) {
    let R = input.radius * IMP_PAD;
    let eyeO = input.object_eye;
    let rayO = input.object_position - eyeO;
    let grid = impostor_grid(normalize(eyeO));
    let t0 = clamp(floor(grid), float2(0.0), float2(IMP_VIEWS - 2.0));
    let f = clamp(grid - t0, float2(0.0), float2(1.0));
    let w = impostor_weights(f);
    let t1 = t0 + (f.x >= f.y ? float2(1.0, 0.0) : float2(0.0, 1.0));
    let t2 = t0 + float2(1.0, 1.0);
    let layer = input.axis0.w;
    let gx = ddx(input.quad) / IMP_VIEWS;
    let gy = ddy(input.quad) / IMP_VIEWS;
    let a = impostor_tile(t0, eyeO, rayO, R, layer, gx, gy);
    let b = impostor_tile(t1, eyeO, rayO, R, layer, gx, gy);
    let c = impostor_tile(t2, eyeO, rayO, R, layer, gx, gy);
    let s = impostor_blend(impostor_blend(a, b, w.x / max(w.x + w.y, 1e-4)), c, (w.x + w.y) / (w.x + w.y + w.z));
    if (s.albedo.a < 0.5) { discard; }
    // Normals take the inverse transpose: the columns over their squared lengths.
    let n = s.normal.x * input.axis0.xyz / dot(input.axis0.xyz, input.axis0.xyz)
        + s.normal.y * input.axis1.xyz / dot(input.axis1.xyz, input.axis1.xyz)
        + s.normal.z * input.axis2.xyz / dot(input.axis2.xyz, input.axis2.xyz);
    world_normal = normalize(n);
    return s.albedo;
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
