// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp_fast.wgsl.vs_sky
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];
#include "djk_shared/interface__VertexIn_fb8c6b4c3b4d.slang"
#include "djk_shared/interface__VertexOut_ee2949270414.slang"
#include "djk_shared/interface__LegacyStampGpu_15263a3d7c3e.slang"

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

bool ninja_snow_composite_mode() {
    return surface_deformation.header.y == FOOTPRINT_MODE_NINJA_COMPOSITE;
}

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;
#include "djk_shared/materials__surface_material_id_b4e62567f97f.slang"

static const uint MATERIAL_SNOW_WORD = 14u;

bool is_authored_snow(uint material_word) { return surface_material_id(material_word) == MATERIAL_SNOW_WORD; }

static const uint FOOTPRINT_MODE_NINJA = 3u;
#include "djk_shared/simulation__ninja_snow_vertex_offset_764ef2e10ef0.slang"

static const uint FOOTPRINT_MODE_3D = 2u;
#include "djk_shared/simulation__snowflow_falloff_44b6199e2be2.slang"

[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0;

[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler;

[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1;
#include "djk_shared/simulation__snowflow_sample_uv_60e7b8b90ec6.slang"
#include "djk_shared/materials__Material_620f86f64d48.slang"

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise;

[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler;
#include "djk_shared/simulation__foliage_noise_position_ccfb7d7a44d4.slang"
#include "djk_shared/interface__Camera_eb1dd4ff6efe.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
#include "djk_shared/materials__shader_stage_time_27f2f3f677f3.slang"

float2 generated_uv(VertexIn input) {
    var uv = input.uv;
    if (material.header.x == 1u) {
        uv = input.lightmap_uv;
    }
    if (material.header.x == 2u) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if (material.header.x == 3u) {

        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);

        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;
#include "djk_shared/interface__baked_additive_vertex_gain_8697ce7b93dd.slang"

VertexOut fast_world_vertex(VertexIn input, uint instance_index) {
    VertexOut output = {};
    let deformation = deform_surface_deformation_vertex(
        input.position,
        input.normal,
        material.header.w,
        instance_index,
        true
    );
    let world_position = foliage_wind_position(deformation.xyz, material.header.w, camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if ((material.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }

    let cached_static_ao = select((camera.render_flags.y & 1u) != 0u, input.static_ao, 1.0);
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, cached_static_ao);
    output.world_position = world_position;
    output.world_normal = surface_deformation_vertex_normal(
        input.position, input.normal, material.header.w, instance_index, true
    );

    let shell_kind = select(instance_index != 0u, 1u, 0u);
    output.shell_kind = shell_kind | (camera.render_flags.z << 1u);
    output.shell_coverage = deformation.w;
    return output;
}

[shader("vertex")]
VertexOut vs_sky(VertexIn input, uint instance_index : SV_InstanceID) {
    var output = fast_world_vertex(input, instance_index);
    output.clip_position.z = 0.0;
    return output;
}
