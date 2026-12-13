// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.ground.wgsl.ground_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
#include "djk_shared/simulation__CloudUniforms_1d9b6cdf12b9.slang"

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;

static const float EXTENT = 40000.0;
#include "djk_shared/helpers__world_to_planet_8db5cb57f2e3.slang"
#include "djk_shared/helpers__ray_sphere_second_47f01b24ef6a.slang"
#include "djk_shared/helpers__planet_to_world_a6879ea8b11f.slang"

[[vk::binding(1, 2)]] Texture2D<float4> local_weather;

[[vk::binding(7, 2)]] SamplerState repeat_sampler;
#include "djk_shared/helpers__shape_altering_b7b49e405d4d.slang"

[[vk::binding(4, 2)]] Texture2D<float4> turbulence_map;

[[vk::binding(2, 2)]] Texture3D<float4> shape_volume;

[[vk::binding(3, 2)]] Texture3D<float4> detail_volume;

static const float WISP_MEAN = 0.17;

static const float BUMP_MEAN = 0.35;

static const float CARVE_CONTRAST = 0.47;

static const float BILLOW_MEAN = 0.29;
#include "djk_shared/helpers__detail_erosion_6a23c561ac8c.slang"

static const float DETAIL_SIZE = 128.0;

static const float DETAIL_STEP_SHARE = 0.125;

static const float DETAIL_PIXEL_SHARE = 0.5;

static const float DETAIL_COARSE_LOD = 3.0;
#include "djk_shared/helpers__detail_lod_378bb165496d.slang"

[[vk::binding(0, 3)]] [vk::image_format("rgba8")] RWTexture2D<float4> ground_out;

[shader("compute")]
[numthreads(64, 1, 1)]
void ground_main(uint3 id : SV_DispatchThreadID) {
    let size = uint(clouds.ground.x);
    let index = uint(clouds.ground.y) + id.x;
    if (id.x >= uint(clouds.ground.z) || index >= size * size) {
        return;
    }
    let texel = uint2(index % size, index / size);

    let at = (float2(texel) + 0.5) / float(size) * EXTENT;
    let camera = clouds.camera.xz - clouds.drift.xz;
    let nearest = at + EXTENT * round((camera - at) / EXTENT);
    let world = nearest + clouds.drift.xz;
    let ground = world_to_planet(float3(world.x, 0.0, world.y));
    let toward = clouds.ground_light.xyz;

    let enter = max(ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.w), 0.0);
    let leave = ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.z);
    var optical_depth = 0.0;
    if (toward.y > 0.0 && leave > enter && enter >= 0.0) {
        let steps = int(clouds.ground.w);
        let step_size = (leave - enter) / float(steps);
        for (var i = 0; i < steps; i++) {
            let position = ground + toward * (enter + (float(i) + 0.5) * step_size);
            let height = length(position) - clouds.sun.w;
            let uv = weather_uv(position);
            let weather = sample_weather(uv, height, 0.0, true);
            if (any(weather.density > float4(clouds.shadow_march.w))) {
                let media = sample_media(weather, position, uv, 0.0, 0.5);
                optical_depth += media.extinction * step_size;
            }
        }
    }
    djk_store(ground_out, texel, float4(exp(-optical_depth), 0.0, 0.0, 1.0));
}
