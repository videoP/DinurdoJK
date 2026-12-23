// WP06: runtime-composed source candidate: shared_snow_stub
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
#include "shared_foliage.slang"
static const uint MAX_SURFACE_DEFORMATION_STAMPS = 32u;
static const uint FOOTPRINT_MODE_2D = 1u;
static const uint FOOTPRINT_MODE_3D = 2u;
static const uint FOOTPRINT_MODE_NINJA = 3u;
static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;
static const uint MATERIAL_SNOW_WORD = 14u;
static const float JKA_MARK_RADIUS = 6.0;

struct LegacyStampGpu {
    float4 position_half_width;
    float4 forward_half_length;
    float4 normal_depth;
    uint4 foot_kind;
};

struct SurfaceDeformationUniform {
    uint4 header;
    uint4 snowflow_header;
    float4 snowflow_params;
    float4 snowflow_params2;
    float4 legacy_bounds;
    LegacyStampGpu stamps[32];
};

[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation : register(b21, space1);
[[vk::binding(22, 1)]] Texture2D<float4> stock_footstep_l : register(t22, space1);
[[vk::binding(23, 1)]] Texture2D<float4> stock_footstep_r : register(t23, space1);
[[vk::binding(24, 1)]] SamplerState stock_footstep_sampler : register(s24, space1);
[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0 : register(t25, space1);
[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1 : register(t26, space1);
[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler : register(s27, space1);

uint surface_material_id(uint material_word) { return (material_word & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT; }
bool is_authored_snow(uint material_word) { return surface_material_id(material_word) == MATERIAL_SNOW_WORD; }

bool ninja_snow_composite_mode() {
    return surface_deformation.header.y == FOOTPRINT_MODE_NINJA_COMPOSITE;
}

bool ninja_snow_mode() {
    return surface_deformation.header.y == FOOTPRINT_MODE_NINJA || ninja_snow_composite_mode();
}

float ninja_snow_weight(float3 position) {
    let radius = surface_deformation.snowflow_params2.z;
    let distance_to_focus = distance(position.xz, surface_deformation.legacy_bounds.xy);
    return 1.0 - smoothstep(radius * 0.8, radius, distance_to_focus);
}

struct NinjaSnowShading {
    float3 color_scale;
    float3 normal;
    float roughness;
    // Weather ground: absolute snow colour and its cover (0 on authored snow);
    // layer weights the snow normal/roughness over the material (1 on authored snow).
    float3 color;
    float cover;
    float layer;
    // Weather ground: the composite's unlit emissive and UE Specular input.
    float3 emissive;
    float specular;
};
NinjaSnowShading djk_make_NinjaSnowShading(float3 p_color_scale, float3 p_normal, float p_roughness) { NinjaSnowShading v; v.color_scale = p_color_scale; v.normal = p_normal; v.roughness = p_roughness; v.color = float3(0.0); v.cover = 0.0; v.layer = 1.0; v.emissive = float3(0.0); v.specular = 0.0; return v; }

float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
    return float3(0.0);
}

NinjaSnowShading ninja_snow_material(float3 position, float3 normal, float3 eye, float3 direction) {
    return djk_make_NinjaSnowShading(float3(1.0), normal, 1.0);
}

bool ninja_snow_receiver_active(uint shell_kind, uint material_word, uint tc_gen, uint flags) {
    if ((!is_authored_snow(material_word) || tc_gen == 1u)) { return false; }
    if ((ninja_snow_composite_mode())) {
        return shell_kind == 0u && surface_deformation.snowflow_header.z != 0u && ((flags & MATERIAL_FLAG_OPAQUE_STAGE) != 0u || (material_word & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE) != 0u) && (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) == 0u;
    }
    return shell_kind == 1u && surface_deformation.header.y == FOOTPRINT_MODE_NINJA
        && surface_deformation.snowflow_header.y != 0u;
}
float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow) {
    
    return float4(lerp(base.rgb * snow.color_scale, snow.color, snow.cover), base.a);
}
bool xz_inside_bounds(float2 position, float4 bounds) {
    return position.x >= bounds.x && position.y >= bounds.y && position.x <= bounds.z && position.y <= bounds.w;
}

float3x3 footprint_basis(LegacyStampGpu stamp) {
    let n = normalize(stamp.normal_depth.xyz);
    var forward = stamp.forward_half_length.xyz - n * dot(stamp.forward_half_length.xyz, n);
    if ((dot(forward, forward) < 1e-5)) {
        let helper = djk_select(float3(1.0,0.0,0.0), float3(0.0,0.0,1.0), abs(n.x) > 0.8);
        forward = cross(n, helper);
    }
    forward = normalize(forward);
    return transpose(float3x3(normalize(cross(n, forward)), forward, n));
}
float4 sample_stock_footprint(uint kind, float2 uv) {
    if ((kind == 0u)) { return stock_footstep_l.SampleLevel(stock_footstep_sampler, uv, 0.0); }
    return stock_footstep_r.SampleLevel(stock_footstep_sampler, uv, 0.0);
}
float4 shade_stock_2d_footprints(float3 world_position, float4 color) {
    if ((surface_deformation.header.x == 0u || !xz_inside_bounds(world_position.xz, surface_deformation.legacy_bounds))) {
        return color;
    }
    var out_color = color;
    let count = min(surface_deformation.header.x, MAX_SURFACE_DEFORMATION_STAMPS);
    let available = surface_deformation.header.z;
    for (var i = 0u; i < count; i = i + 1u) {
        let stamp = surface_deformation.stamps[i];
        let coarse = world_position.xz - stamp.position_half_width.xz;
        if ((abs(coarse.x) > 8.5 || abs(coarse.y) > 12.5 || abs(world_position.y - stamp.position_half_width.y) > 5.0)) { continue; }
        let kind = min(stamp.foot_kind.x, 1u);
        if (((available & (1u << kind)) == 0u)) { continue; }
        let basis = footprint_basis(stamp);
        let delta = world_position - stamp.position_half_width.xyz;
        if ((abs(dot(delta, transpose(basis)[2])) > 3.0)) { continue; }
        let local = float2(dot(delta,transpose(basis)[0]), dot(delta,transpose(basis)[1])) / JKA_MARK_RADIUS;
        if ((abs(local.x) > 1.0 || abs(local.y) > 1.0)) { continue; }
        let mark = sample_stock_footprint(kind, float2(0.5 + local.x*0.5, 0.5 - local.y*0.5));
        let blend_mode = (surface_deformation.header.w >> (kind * 4u)) & 0x0fu;
        if ((blend_mode == 1u)) { out_color = float4(out_color.rgb * mark.rgb, out_color.a); }
        else if ((blend_mode == 2u)) { out_color = float4(out_color.rgb * (float3(1.0)-mark.rgb), out_color.a); }
        else if ((blend_mode == 3u)) { out_color = float4(out_color.rgb + mark.rgb, out_color.a); }
        else { out_color = float4(lerp(out_color.rgb, mark.rgb, clamp(mark.a,0.0,1.0)), out_color.a); }
    }
    return out_color;
}

float2 snowflow_uv(float2 world_xz) {
    return frac(world_xz / surface_deformation.snowflow_params.z);
}
float snowflow_falloff(float2 world_xz) {
    if ((surface_deformation.snowflow_header.y == 0u)) { return 0.0; }
    let centre = surface_deformation.snowflow_params.xy;
    let size = surface_deformation.snowflow_params.z;
    let d = abs(world_xz - centre) / (size * 0.5);
    return 1.0 - smoothstep(0.80, 0.96, max(d.x, d.y));
}
float4 snowflow_sample_uv(float2 uv) {
    if ((surface_deformation.snowflow_header.x == 0u)) {
        return snowflow_field_0.SampleLevel(snowflow_field_sampler, uv, 0.0);
    }
    return snowflow_field_1.SampleLevel(snowflow_field_sampler, uv, 0.0);
}
float4 snowflow_sample(float2 world_xz) {
    return snowflow_sample_uv(snowflow_uv(world_xz));
}

float snowflow_hash21(float2 p) {
    var p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}
float2 snowflow_grad2(float2 i) {
    let a = snowflow_hash21(i) * 6.28318530718;
    return float2(cos(a), sin(a));
}
float snowflow_noise2(float2 p) {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ga = snowflow_grad2(i + float2(0.0, 0.0));
    let gb = snowflow_grad2(i + float2(1.0, 0.0));
    let gc = snowflow_grad2(i + float2(0.0, 1.0));
    let gd = snowflow_grad2(i + float2(1.0, 1.0));
    let va = dot(ga, f - float2(0.0, 0.0));
    let vb = dot(gb, f - float2(1.0, 0.0));
    let vc = dot(gc, f - float2(0.0, 1.0));
    let vd = dot(gd, f - float2(1.0, 1.0));
    return va + (vb - va) * u.x + (vc - va) * u.y
        + (va - vb - vc + vd) * u.x * u.y;
}

float snowflow_filtered_height(float2 world_xz) {
    let w = snowflow_falloff(world_xz);
    if ((w <= 0.0)) { return 0.0; }
    let size = surface_deformation.snowflow_params.z;
    let spacing = surface_deformation.snowflow_params2.y;
    let base = snowflow_uv(world_xz);
    let r = spacing / size;
    var acc = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let wt = float((2 - abs(i)) * (2 - abs(j))) * (1.0 / 16.0);
            let s = snowflow_sample_uv(base + float2(float(i), float(j)) * r);
            acc += (s.g - s.r) * wt;
        }
    }
    return acc * w;
}

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal) {
    let w = snowflow_falloff(world_position.xz);
    if ((w <= 0.0)) { return normalize(base_normal); }
    let step = surface_deformation.snowflow_params.w * 2.0;
    let a = snowflow_sample(world_position.xz + float2(step,0.0));
    let b = snowflow_sample(world_position.xz - float2(step,0.0));
    let c = snowflow_sample(world_position.xz + float2(0.0,step));
    let d = snowflow_sample(world_position.xz - float2(0.0,step));
    let gx = ((a.g-a.r) - (b.g-b.r)) / (2.0*step) * w;
    let gz = ((c.g-c.r) - (d.g-d.r)) / (2.0*step) * w;

    return normalize(base_normal + float3(-gx, 0.0, -gz));
}

float4 deform_surface_deformation_vertex(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {

    if ((ninja_snow_composite_mode())) {
        return float4(position, 0.0);
    }
    if ((!allow_shell || instance_index == 0u ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35)) {
        return float4(position, 0.0);
    }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_NINJA && surface_deformation.snowflow_header.y != 0u)) {
        let n = normalize(normal);
        return float4(position + ninja_snow_vertex_offset(position, n) * ninja_snow_weight(position) + n * 0.025, 1.0);
    }
    if ((surface_deformation.header.y != FOOTPRINT_MODE_3D)) { return float4(position, 0.0); }
    let height = max(snowflow_filtered_height(position.xz), 0.0);
    return float4(position + normalize(normal) * (height + 0.025), 1.0);
}

float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {
    if ((!allow_shell || instance_index == 0u || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35)) {
        return normalize(normal);
    }
    return snowflow_deformed_normal(position, normal);
}

bool surface_deformation_should_discard(float3 world_position, uint material_word, float3 world_normal, uint shell_kind, float shell_coverage, float2 pixel_position, bool allow_shell) {
    if ((shell_kind == 0u)) { return false; }
    if ((ninja_snow_composite_mode())) { return true; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_NINJA)) {
        return !allow_shell || surface_deformation.snowflow_header.y == 0u ||
            !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
            ninja_snow_weight(world_position) <= 0.0;
    }
    if ((!allow_shell || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
        snowflow_falloff(world_position.xz) <= 0.0)) { return true; }

    return false;
}

float4 shade_snowflow_state(float3 world_position, float4 color) {
    let weight = snowflow_falloff(world_position.xz);
    if ((weight <= 0.001)) { return color; }

    let d_uv = snowflow_uv(world_position.xz);
    let center = snowflow_sample_uv(d_uv);
    if ((max(max(center.r, center.g), center.b) < 0.00001)) { return color; }
    let ddx_w = ddx(world_position);
    let ddy_w = ddy(world_position);
    let footprint_min = max(min(length(ddx_w.xz), length(ddy_w.xz)), 1e-4);
    let deform_texel = surface_deformation.snowflow_params.w;
    let step = max(deform_texel * 2.0, footprint_min * 1.4);
    let e_uv = step / surface_deformation.snowflow_params.z;
    let dx_a = snowflow_sample_uv(d_uv + float2(e_uv, 0.0));
    let dx_b = snowflow_sample_uv(d_uv - float2(e_uv, 0.0));
    let dz_a = snowflow_sample_uv(d_uv + float2(0.0, e_uv));
    let dz_b = snowflow_sample_uv(d_uv - float2(0.0, e_uv));
    let wide = clamp(footprint_min / (deform_texel * 4.0), 0.0, 1.0) * 0.8;
    let state = lerp(center, (center + dx_a + dx_b + dz_a + dz_b) * 0.2, wide);

    let metres_per_unit = surface_deformation.snowflow_params2.x;
    let deform_depth = state.r * metres_per_unit * weight;
    let deform_berm = state.g * metres_per_unit * weight;
    let compression = clamp(state.b, 0.0, 1.0) * weight;

    var rgb = color.rgb;

    let trough_dark = clamp(deform_depth * 1.15 + compression * 0.20, 0.0, 1.0);
    rgb *= lerp(float3(1.0), float3(0.84, 0.87, 0.92), trough_dark * 0.40);
    if ((deform_berm > 0.002)) {
        let loose = clamp(deform_berm * 5.0, 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(1.047, 1.040, 1.021), loose * 0.55);

        let slope_x = ((dx_a.g - dx_a.r) - (dx_b.g - dx_b.r)) / max(2.0 * step, 1e-4);
        let slope_z = ((dz_a.g - dz_a.r) - (dz_b.g - dz_b.r)) / max(2.0 * step, 1e-4);
        let berm_slope = smoothstep(0.06, 0.62, length(float2(slope_x, slope_z))) * weight;
        rgb *= lerp(float3(1.0), float3(0.72, 0.77, 0.86), berm_slope * 0.68);

        let inner_berm = clamp(loose * (deform_depth * 2.2 + compression * 0.9), 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(0.86, 0.89, 0.94), inner_berm * 0.34);
        let world_m = world_position.xz * metres_per_unit;
        let chunk = snowflow_noise2(world_m * 34.0) * 0.5 + 0.5;
        rgb *= 1.0 - loose * 0.10 * chunk;
    }
    
    rgb *= lerp(float3(1.0), float3(0.725, 0.751, 0.799), compression * 0.85);
    let ao = 1.0 - clamp(deform_depth * 1.9, 0.0, 1.0) * 0.38;
    let cave_tint = lerp(float3(1.0), float3(0.55,0.72,1.0), (1.0-ao)*0.95);
    rgb *= ao * cave_tint;
    return float4(rgb, color.a);
}

float4 shade_surface_deformation(float3 world_position, float3 world_normal, uint material_word, uint tc_gen, uint shell_kind, float shell_darkness, float4 color) {
    if ((tc_gen == 1u)) { return color; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_2D)) {
        if ((!is_authored_snow(material_word))) { return color; }
        return shade_stock_2d_footprints(world_position, color);
    }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_3D && is_authored_snow(material_word))) {

        return shade_stock_2d_footprints(world_position, shade_snowflow_state(world_position, color));
    }
    return color;
}
