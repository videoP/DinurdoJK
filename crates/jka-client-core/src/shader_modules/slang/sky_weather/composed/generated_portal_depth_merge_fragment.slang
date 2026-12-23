// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.generated.portal_depth_merge.fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
uint2 djk_dimensions(Texture2D<float> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

struct Output {
    float depth : SV_Depth;
};
Output make_Output(float a0) { Output result; result.depth = a0; return result; }

[[vk::binding(1, 0)]] Texture2D<float> portal_depth;

struct Merge {
    row_major float4x4 inverse_view_projection;
    row_major float4x4 view_projection;
    float4 position_scale;
};

[[vk::binding(0, 0)]] ConstantBuffer<Merge> merge;

[shader("fragment")]
Output fragment(float4 position : SV_Position) {
    let size = float2(djk_dimensions(portal_depth));
    let source = djk_load(portal_depth, int2(position.xy), 0);
    if (source <= 0.0) {
        discard;
    }
    if (merge.position_scale.w < 0.0) {

        return make_Output(1.0);
    }
    let ndc = float2(position.x / size.x * 2.0 - 1.0, 1.0 - position.y / size.y * 2.0);
    var world = mul(float4(ndc, source, 1.0), merge.inverse_view_projection);
    world = world / world.w;
    let eye = merge.position_scale.xyz;
    let moved = eye + (world.xyz - eye) * merge.position_scale.w;
    let clip = mul(float4(moved, 1.0), merge.view_projection);
    if (clip.w <= 0.0) {
        discard;
    }
    let depth = clip.z / clip.w;
    if (depth <= 0.0) {
        discard;
    }
    return make_Output(min(depth, 1.0));
}
