// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.environment.blue_water_air.wgsl.fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2D<float> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint3 djk_dimensions(Texture3D<float4> tex, uint lod = 0) { uint w,h,d, levels; tex.GetDimensions(lod,w,h,d,levels); return uint3(w,h,d); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

[[vk::binding(1, 0)]] Texture2D<float4> scene_color;

[[vk::binding(2, 0)]] Texture2D<float> scene_depth;

struct HostAir {
    row_major float4x4 inverse_view_projection;
    float4 eye;
    float4 viewport;
    float4 roof_uv;
};

[[vk::binding(0, 0)]] ConstantBuffer<HostAir> host;

[[vk::binding(5, 0)]] Texture2D<float4> roof_field;

struct AerialSample {
    float3 inscatter;
    float3 transmittance;
};

static const float AERIAL_NEAR = 20.0;

static const float AERIAL_FAR = 450000.0;

static const float AERIAL_SLICES = 32.0;

float aerial_slice_of(float distance) {
    let k = log(max(distance, AERIAL_NEAR) / AERIAL_NEAR) / log(AERIAL_FAR / AERIAL_NEAR) * (AERIAL_SLICES - 1.0);
    return clamp(k, 0.0, AERIAL_SLICES - 1.0);
}

float aerial_near_share(float distance) {
    return clamp(distance / AERIAL_NEAR, 0.0, 1.0);
}

AerialSample aerial_sample(Texture3D<float4> volume, SamplerState volume_sampler, float2 uv, float distance) {
    let at = clamp(uv, float2(0.0), float2(1.0));
    let k = aerial_slice_of(distance);
    let layers = 2.0 * AERIAL_SLICES;
    let share = aerial_near_share(distance);
    AerialSample air = {};
    air.inscatter = volume.SampleLevel(volume_sampler, float3(at, (k + 0.5) / layers), 0.0).rgb * share;
    let opacity = volume.SampleLevel(volume_sampler, float3(at, (AERIAL_SLICES + k + 0.5) / layers), 0.0).rgb;
    air.transmittance = 1.0 - opacity * share;
    return air;
}

[[vk::binding(3, 0)]] Texture3D<float4> air_volume;

[[vk::binding(4, 0)]] SamplerState air_sampler;

[shader("fragment")]
float4 fragment(float4 pixel : SV_Position) : SV_Target0 {
 let p=int2(pixel.xy);
 let color=djk_load(scene_color,p,0);
 let depth=djk_load(scene_depth,p,0);
 if (depth<=0.0) {return color;}
 let uv=pixel.xy*host.viewport.zw;
 let djk_point=mul(float4(uv.x*2.0-1.0,1.0-uv.y*2.0,depth,1.0), host.inverse_view_projection);
 let world=djk_point.xyz/djk_point.w;

 let midpoint = (world + host.eye.xyz) * (0.5 * 40.0) + float3(0.0, host.eye.w, 0.0);
 let roof_uv = (midpoint.xz - host.roof_uv.xy) * host.roof_uv.zw;
 if (host.roof_uv.z > 0.0 && all(roof_uv >= float2(0.0)) && all(roof_uv < float2(1.0))) {

     let cover = djk_load(roof_field, int2(roof_uv * float2(djk_dimensions(roof_field))), 0).xy;
     let height = midpoint.y + 8.0;
     let above = select(cover.x > height, cover.x, cover.y);
     if (above > height && above < height + 2048.0) { return color; }
 }
 let air=aerial_sample(air_volume,air_sampler,uv,distance(world,host.eye.xyz));
 return float4(color.rgb*air.transmittance+air.inscatter,color.a);
}
