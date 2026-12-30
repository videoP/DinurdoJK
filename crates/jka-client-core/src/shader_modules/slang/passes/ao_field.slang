// Reed, "Ambient Occlusion Fields" (GDC 2012): multiply one posed caster's field over the scene.
// Draws the field's box; ao_receiver.slang already found the surface at each pixel.
// DJK_OVERLAP (render_defined) instead adds up the boxes each pixel is worked on for (r_aoDebug 2).
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/ao_frame.slang"

// `Caster` in renderer/ao_fields/pass.rs.
struct Caster {
    float4x4 world_to_local;
    float4x4 local_to_world;
    // The field's box. minimum.w: offset along the receiver normal, in cells. extent.w: least depth in reach.
    float4 minimum;
    float4 extent;
    float4 dims_strength;
    // The model's own bounds, whose surfaces stay unshaded. own_minimum.w: 0 none, 1 in local space, 2 in render space.
    // own_extent.w: the part of its size that may stand in the ground.
    float4 own_minimum;
    float4 own_extent;
    // The part of the box that can darken anything, which is what is drawn.
    // w: 1 draws its far side in front of everything, for a camera within it.
    float4 reach_minimum;
    // w: 1 mirrors its winding.
    float4 reach_extent;
};

struct FieldOut {
    float4 pos : SV_Position;
    [[vk::location(0)]] nointerpolation uint instance : TEXCOORD0;
};

[[vk::binding(1, 0)]] StructuredBuffer<Caster> casters : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<uint2> receivers : register(t2, space0);
[[vk::binding(0, 1)]] Texture3D<float4> field : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState linear_sampler : register(s1, space1);

// A model may stand this deep in the ground, in the units of its bounds.
static const float SUNK_UNITS = 8.0;

#ifdef DJK_OVERLAP
// Red read the field, blue stopped before that. Either is full at 16 boxes.
static const float4 FULL_WORK = float4(1.0 / 16.0, 0.0, 0.0, 1.0);
#define STOP return float4(0.0, 0.0, 1.0 / 16.0, 1.0)
#define UNCHANGED return FULL_WORK
#else
#define STOP discard
#define UNCHANGED discard
#endif

[shader("vertex")]
FieldOut vs_main(uint i : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    let p = casters[instance];
    // A cube as one strip of 14 vertices.
    var corner = float3(float((0x287au >> i) & 1u), float((0x02afu >> i) & 1u), float((0x31e3u >> i) & 1u));
    if (p.reach_extent.w > 0.5) { corner.x = 1.0 - corner.x; }
    let local = p.reach_minimum.xyz + corner * p.reach_extent.xyz;
    var result = (FieldOut)0;
    result.pos = mul(mul(float4(local, 1.0), p.local_to_world), frame.view_proj);
    if (p.reach_minimum.w > 0.5) { result.pos.z = result.pos.w; }
    result.instance = instance;
    return result;
}

// Whether a surface point is the model's own. Its bounds also reach into ground it stands in:
// that ground faces up, into the bounds, right at their edge.
bool own_surface(Caster p, float3 at, float3 n, bool faces_up) {
    let low = at - p.own_minimum.xyz;
    let high = p.own_extent.xyz - low;
    if (any(low < float3(-0.5)) || any(high < float3(-0.5))) { return false; }
    let sunk = min(float3(SUNK_UNITS), p.own_extent.xyz * p.own_extent.w);
    let ground = (low < sunk && n > float3(0.7)) || (high < sunk && n < float3(-0.7));
    return !(faces_up && any(ground));
}

[shader("fragment")]
float4 fs_main(FieldOut input) : SV_Target0 {
    let pixel = int2(input.pos.xy);
    let receiver = receivers.Load(int3(pixel, 0));
    let p = casters[input.instance];
    let depth = asfloat(receiver.x);
    // Behind the box, or no surface. The slack is one step of a 16-bit depth buffer.
    if (receiver.x == 0u || depth < p.extent.w - 0.00002) { STOP; }
    let world = world_at(pixel * DJK_STEP, depth);
    let n = unpack_normal(receiver.y);
    if (p.own_minimum.w > 1.5 && own_surface(p, world, n, n.y > 0.7)) { STOP; }
    let local = mul(float4(world, 1.0), p.world_to_local).xyz;
    let within = local - p.reach_minimum.xyz;
    if (any(within < float3(0.0)) || any(within > p.reach_extent.xyz)) { STOP; }
    let uvw = (local - p.minimum.xyz) / p.extent.xyz;
    let local_n = normalize(mul(float4(n, 0.0), transpose(p.local_to_world)).xyz);
    if (p.own_minimum.w == 1.0 && own_surface(p, local, local_n, n.y > 0.7)) { STOP; }
    let cone = field.SampleLevel(linear_sampler, uvw + p.minimum.w * local_n / p.dims_strength.xyz, 0.0);
    let w = cone.a;
    if (w <= 0.0) { UNCHANGED; }
    let raw = mul(float4(cone.rgb * 2.0 - 1.0, 0.0), p.local_to_world).xyz;
    let dir = raw * rsqrt(max(dot(raw, raw), 1e-10));
    let ao = 1.0 - p.dims_strength.w * w * clamp(dot(n, dir) / (2.0 * max(w, 1e-6)) + 0.5, 0.0, 1.0);
    if (ao >= 1.0) { UNCHANGED; }
#ifdef DJK_OVERLAP
    return FULL_WORK;
#else
    return float4(float3(clamp(ao, 0.0, 1.0)), 1.0);
#endif
}
