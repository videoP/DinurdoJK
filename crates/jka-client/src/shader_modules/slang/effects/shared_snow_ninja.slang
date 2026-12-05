// WP06: runtime-composed source candidate: shared_snow_ninja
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
};
NinjaSnowShading djk_make_NinjaSnowShading(float3 p_color_scale, float3 p_normal, float p_roughness) { NinjaSnowShading v; v.color_scale = p_color_scale; v.normal = p_normal; v.roughness = p_roughness; return v; }

float3 ninja_snow_vertex_offset_stub(float3 position, float3 normal) {
    return float3(0.0);
}

NinjaSnowShading ninja_snow_material_stub(float3 position, float3 normal, float3 eye, float3 direction) {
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
    
    return float4(base.rgb * snow.color_scale, base.a);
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

struct NinjaSnowHumpy1Parallax {
    float2 offset;
    float intersection;
    float height_ratio;
    bool hit;
    bool valid;
};
NinjaSnowHumpy1Parallax djk_make_NinjaSnowHumpy1Parallax(float2 p_offset, float p_intersection, float p_height_ratio, bool p_hit, bool p_valid) { NinjaSnowHumpy1Parallax v; v.offset = p_offset; v.intersection = p_intersection; v.height_ratio = p_height_ratio; v.hit = p_hit; v.valid = p_valid; return v; }

struct NinjaSnowHumpy1Surface {
    float3 base_color;
    float3 emissive;
    float3 normal_raw;
    float roughness_raw;
    float specular;
    float opacity_raw;
    NinjaSnowHumpy1Parallax parallax;
    float pixel_depth_offset_cm;
    bool pixel_depth_offset_valid;
};
NinjaSnowHumpy1Surface djk_make_NinjaSnowHumpy1Surface(float3 p_base_color, float3 p_emissive, float3 p_normal_raw, float p_roughness_raw, float p_specular, float p_opacity_raw, NinjaSnowHumpy1Parallax p_parallax, float p_pixel_depth_offset_cm, bool p_pixel_depth_offset_valid) { NinjaSnowHumpy1Surface v; v.base_color = p_base_color; v.emissive = p_emissive; v.normal_raw = p_normal_raw; v.roughness_raw = p_roughness_raw; v.specular = p_specular; v.opacity_raw = p_opacity_raw; v.parallax = p_parallax; v.pixel_depth_offset_cm = p_pixel_depth_offset_cm; v.pixel_depth_offset_valid = p_pixel_depth_offset_valid; return v; }

struct NinjaSnowHumpy1Inputs {
    float2 sim_uv;
    float2 sim_dx;
    float2 sim_dy;
    float2 tile1_uv;
    float2 tile1_dx;
    float2 tile1_dy;
    float2 tile2_uv;
    float2 tile2_dx;
    float2 tile2_dy;
    float3 world_position_cm;
    float3 world_dx_cm;
    float3 world_dy_cm;
    float3 camera_vector_ws;
    float3 camera_direction_ws;
    float3 vertex_normal_ws;
    float3 camera_parallax_basis;
    column_major float3x3 world_to_tangent;
    float two_sided_sign;
    float inverse_density_on_alpha;
    float roughness_distance_fade;
    bool finite_sim_domain;
    bool sim_ready;
};
NinjaSnowHumpy1Inputs djk_make_NinjaSnowHumpy1Inputs(float2 p_sim_uv, float2 p_sim_dx, float2 p_sim_dy, float2 p_tile1_uv, float2 p_tile1_dx, float2 p_tile1_dy, float2 p_tile2_uv, float2 p_tile2_dx, float2 p_tile2_dy, float3 p_world_position_cm, float3 p_world_dx_cm, float3 p_world_dy_cm, float3 p_camera_vector_ws, float3 p_camera_direction_ws, float3 p_vertex_normal_ws, float3 p_camera_parallax_basis, float3x3 p_world_to_tangent, float p_two_sided_sign, float p_inverse_density_on_alpha, float p_roughness_distance_fade, bool p_finite_sim_domain, bool p_sim_ready) { NinjaSnowHumpy1Inputs v; v.sim_uv = p_sim_uv; v.sim_dx = p_sim_dx; v.sim_dy = p_sim_dy; v.tile1_uv = p_tile1_uv; v.tile1_dx = p_tile1_dx; v.tile1_dy = p_tile1_dy; v.tile2_uv = p_tile2_uv; v.tile2_dx = p_tile2_dx; v.tile2_dy = p_tile2_dy; v.world_position_cm = p_world_position_cm; v.world_dx_cm = p_world_dx_cm; v.world_dy_cm = p_world_dy_cm; v.camera_vector_ws = p_camera_vector_ws; v.camera_direction_ws = p_camera_direction_ws; v.vertex_normal_ws = p_vertex_normal_ws; v.camera_parallax_basis = p_camera_parallax_basis; v.world_to_tangent = p_world_to_tangent; v.two_sided_sign = p_two_sided_sign; v.inverse_density_on_alpha = p_inverse_density_on_alpha; v.roughness_distance_fade = p_roughness_distance_fade; v.finite_sim_domain = p_finite_sim_domain; v.sim_ready = p_sim_ready; return v; }

struct NinjaSnowMaterialProfile {
    float parallax_height;
    float parallax_max_steps;
    float parallax_tolerance;
    float tile2_gain;
    float tiles_power;
    float tiles_gain;
    float3 color_low;
    float3 color_high;
    float color_power;
    float normal_offset;
    float normal_intensity;
    float sim_normal_balance;
    float tile_normal_offset;
    float tile_normal_intensity;
    float tile_normal_mask_power;
    float fluid_roughness;
    float tile_roughness;
    float base_roughness;
    float emissive;
};
static const NinjaSnowMaterialProfile NINJA_SNOW_HUMPY1 = { 
    0.0018, 64.0, 0.99, 1.0, 0.4, 1.2,
    float3(0.351104, 0.411240, 0.552557), float3(0.499378, 0.561585, 0.708333), 1.0,
    0.0005, 3.0, 1.0, 0.01, 1.0, 4.0, 1.6, 0.6, 0.3, 0.1
 };

static const NinjaSnowMaterialProfile NINJA_SNOW_COMPOSITE = { 
    0.003, 32.0, 1.0, 0.3, 1.0, 1.0,
    float3(0.347954, 0.487595, 0.661458), float3(0.330083, 0.578744, 0.708333), 0.5,
    0.0006, 6.0, 2.0, 0.02, 4.0, 2.0, 2.0, 0.7, 0.0, 0.14
 };

float4 ninja_snow_humpy1_tile_uvs(float2 world_xy_cm) {
    
    let uv = world_xy_cm * 0.0001;
    return float4(uv * 2.0, uv * 32.0);
}

float3 ninja_snow_humpy1_wpo_cm(Texture2D<float4> tile1, SamplerState tile1_sampler, float2 tile_uv, float3 vertex_normal_ws) {
    let d = tile1.SampleLevel(tile1_sampler, tile_uv, 0.0).r;
    
    let positive = max(d, 0.0);
    let negative = max(-d, 0.0);
    let h = (positive * positive - negative * negative) * 30.0;
    return clamp(vertex_normal_ws * h, float3(-100.0), float3(100.0)) * vertex_normal_ws;
}

float ninja_snow_density_channel(float4 sampled, float inverse_density_on_alpha) {
    
    return djk_select(sampled.b, sampled.a, inverse_density_on_alpha > 0.0);
}

float ninja_snow_sim_density(Texture2D<float4> tex, SamplerState samp, float2 uv, float2 dx, float2 dy, NinjaSnowHumpy1Inputs p) {
    if ((p.finite_sim_domain)) {
        if ((!p.sim_ready || any(uv < float2(0.0)) || any(uv > float2(1.0)))) {
            return 1.0;
        }
        let half_texel = 0.5 / float2(djk_dimensions(tex));
        let clamped = clamp(uv, half_texel, float2(1.0) - half_texel);
        return ninja_snow_density_channel(tex.SampleGrad(samp, clamped, dx, dy), p.inverse_density_on_alpha);
    }
    return ninja_snow_density_channel(tex.SampleGrad(samp, uv, dx, dy), p.inverse_density_on_alpha);
}

NinjaSnowHumpy1Parallax ninja_snow_humpy1_parallax(Texture2D<float4> sim, SamplerState sim_sampler, NinjaSnowHumpy1Inputs p, float tile1_density, NinjaSnowMaterialProfile profile) {
    let tolerance = profile.parallax_tolerance;
    let curvature = max(abs(p.vertex_normal_ws.x), abs(p.vertex_normal_ws.y));
    let base = 1.0 - clamp(tile1_density * (1.0 - pow(tolerance, 0.01)) + curvature, 0.0, 1.0);
    let height_ratio = pow(base, 1.0 / tolerance) * profile.parallax_height;
    let step_count = lerp(profile.parallax_max_steps, 8.0, abs(dot(p.camera_vector_ws, p.vertex_normal_ws)));
    let stepsize = 1.0 / step_count;
    
    if ((p.camera_parallax_basis.z == 0.0)) {
        return djk_make_NinjaSnowHumpy1Parallax(float2(0.0), 0.0, height_ratio, false, false);
    }
    let uv_dist = -p.camera_parallax_basis.xy / p.camera_parallax_basis.z * height_ratio * stepsize;
    var rayheight = 1.0;
    var oldray = 1.0;
    var oldtex = 1.0;
    var offset = float2(0.0);
    let max_steps = int(floor(step_count));
    for (var i = 0; i < max_steps + 2; i += 1) {
        let texatray = ninja_snow_sim_density(sim, sim_sampler, p.sim_uv + offset, p.sim_dx, p.sim_dy, p);
        if ((rayheight < texatray)) {
            let denom = (oldray - oldtex) + (texatray - rayheight);
            if ((denom == 0.0)) {
                return djk_make_NinjaSnowHumpy1Parallax(offset, 0.0, height_ratio, false, false);
            }
            let xintersect = (texatray - rayheight) / denom;
            let yintersect = oldray * xintersect + rayheight * (1.0 - xintersect);
            offset -= xintersect * uv_dist;
            return djk_make_NinjaSnowHumpy1Parallax(offset, yintersect, height_ratio, true, true);
        }
        oldray = rayheight;
        rayheight -= stepsize;
        offset += uv_dist;
        oldtex = texatray;
    }
    return djk_make_NinjaSnowHumpy1Parallax(offset, 0.0, height_ratio, false, true);
}

float3 ninja_snow_height_normal(Texture2D<float4> tex, SamplerState tex_sampler, float2 uv, float2 dx, float2 dy, float distance, float intensity, float inverse_density_on_alpha) {
    let c = ninja_snow_density_channel(tex.SampleGrad(tex_sampler, uv, dx, dy), inverse_density_on_alpha);
    let x = ninja_snow_density_channel(tex.SampleGrad(tex_sampler, uv + float2(distance, 0.0), dx, dy), inverse_density_on_alpha);
    let y = ninja_snow_density_channel(tex.SampleGrad(tex_sampler, uv + float2(0.0, distance), dx, dy), inverse_density_on_alpha);
    return cross(float3(1.0, 0.0, (x-c)*intensity), float3(0.0, 1.0, (y-c)*intensity));
}

NinjaSnowHumpy1Surface ninja_snow_surface_shade(Texture2D<float4> sim, SamplerState sim_sampler, Texture2D<float4> tile1, SamplerState tile1_sampler, Texture2D<float4> tile2, SamplerState tile2_sampler, Texture2D<float4> roughness, SamplerState roughness_sampler, NinjaSnowHumpy1Inputs p, NinjaSnowMaterialProfile profile) {
    let d1 = tile1.SampleGrad(tile1_sampler, p.tile1_uv, p.tile1_dx, p.tile1_dy).r;
    let d2 = tile2.SampleGrad(tile2_sampler, p.tile2_uv, p.tile2_dx, p.tile2_dy).r;
    let pom = ninja_snow_humpy1_parallax(sim, sim_sampler, p, d1, profile);
    let uv = p.sim_uv + pom.offset;
    let uv_dx = ddx(uv);
    let uv_dy = ddy(uv);
    let density = ninja_snow_sim_density(sim, sim_sampler, uv, uv_dx, uv_dy, p);
    
    let tile_density = pow(d1 + d2 * profile.tile2_gain, profile.tiles_power) * profile.tiles_gain;
    let combined = min(density + density * tile_density, 1.0);
    let color_amount = djk_select(pow(max(combined, 0.0), profile.color_power), combined, profile.color_power == 1.0);
    let color = lerp(profile.color_low, profile.color_high, color_amount);

    let sim_x = ninja_snow_sim_density(sim, sim_sampler, uv + float2(profile.normal_offset, 0.0), uv_dx, uv_dy, p);
    let sim_y = ninja_snow_sim_density(sim, sim_sampler, uv + float2(0.0, profile.normal_offset), uv_dx, uv_dy, p);
    let sim_normal = cross(float3(1.0, 0.0, (sim_x-density)*profile.normal_intensity),
        float3(0.0, 1.0, (sim_y-density)*profile.normal_intensity));
    let tile_n1 = ninja_snow_height_normal(tile1, tile1_sampler, p.tile1_uv, p.tile1_dx, p.tile1_dy, profile.tile_normal_offset, profile.tile_normal_intensity, 0.0);
    let tile_n2 = ninja_snow_height_normal(tile2, tile2_sampler, p.tile2_uv, p.tile2_dx, p.tile2_dy, profile.tile_normal_offset, profile.tile_normal_intensity, 0.0);
    let balance = max(1.0 - profile.sim_normal_balance * 0.25, 0.5);
    let base_normal = float3(sim_normal.xy / balance, sim_normal.z * 0.5 * profile.sim_normal_balance + 2.0);
    let normal = (mul(p.world_to_tangent, (base_normal + (tile_n1 + tile_n2) * pow(density, profile.tile_normal_mask_power)))) * p.two_sided_sign;
    let rough_uv = (p.world_position_cm.xy * 0.0001 + pom.offset) * 24.0;
    let r = roughness.Sample(roughness_sampler, rough_uv).r;
    let detail = min(max(normal.x, r), 1.0) * p.roughness_distance_fade;
    let rough = min(max((1.0-density) * profile.fluid_roughness, max((1.0-tile_density)*profile.tile_roughness + profile.base_roughness + detail, -999.0)), p.two_sided_sign);

    var pdo = 0.0;
    var pdo_valid = false;
    let world_dx = length(p.world_dx_cm);
    let world_dy = length(p.world_dy_cm);
    let cos_angle = abs(dot(p.camera_direction_ws, p.camera_vector_ws));
    if ((pom.hit && pom.valid && world_dx > 0.0 && world_dy > 0.0 && cos_angle > 0.0)) {
        let uv_per_cm = max(length(p.sim_dx) / world_dx, length(p.sim_dy) / world_dy);
        if ((uv_per_cm > 0.0)) {
            pdo = length(float3(pom.offset, (1.0-pom.intersection)*pom.height_ratio)) / (uv_per_cm / cos_angle);
            pdo_valid = true;
        }
    }
    return djk_make_NinjaSnowHumpy1Surface(color, color * profile.emissive, normal, rough, 1.0,
        combined, pom, pdo, pdo_valid);
}

float4 ninja_snow_composite_tile_uvs(float2 world_xy_cm) {
    let uv = world_xy_cm * 0.0001;
    return float4(uv, uv * 64.0);
}

float ninja_snow_composite_snow_weight(float3 vertex_normal_ws) {

    let up = max(vertex_normal_ws.z, 0.0);
    return smoothstep(0.07, 0.20, up * up * up + (1.0 - 1.2) * 0.42);
}

float3 ninja_snow_composite_wpo_cm(Texture2D<float4> tile1, SamplerState tile1_sampler, float2 tile_uv, float3 vertex_normal_ws) {
    let density = tile1.SampleLevel(tile1_sampler, tile_uv, 0.0).r;
    let signed_height = sign(density) * pow(abs(density), 4.0) * 80.0;
    let tile_offset = clamp(vertex_normal_ws * (signed_height - 20.0),
        float3(-100.0), float3(100.0));
    let snow = (tile_offset + vertex_normal_ws * 20.0) * vertex_normal_ws;
    let rock = vertex_normal_ws * -10.0;
    return lerp(rock, snow, ninja_snow_composite_snow_weight(vertex_normal_ws));
}

NinjaSnowHumpy1Surface ninja_snow_composite_material(NinjaSnowHumpy1Surface surface, float3 vertex_normal_ws) {
    var snow = surface;
    let weight = ninja_snow_composite_snow_weight(vertex_normal_ws);
    let rock_color = float3(0.130208, 0.112244, 0.097656);
    snow.base_color = lerp(rock_color, snow.base_color, weight);
    snow.emissive = lerp(rock_color * 0.2, snow.emissive, weight);
    snow.normal_raw = lerp(float3(0.0, 0.0, 1.0), snow.normal_raw, weight);
    snow.roughness_raw = lerp(0.7, snow.roughness_raw, weight);
    snow.specular = lerp(0.5, snow.specular, weight);
    snow.opacity_raw = lerp(1.0, snow.opacity_raw, weight);
    snow.pixel_depth_offset_cm *= weight;
    return snow;
}

float3 ninja_snow_ue(float3 v) {
    return float3(v.x, -v.z, v.y);
}

float3 ninja_snow_jka(float3 v) {
    return float3(v.x, v.z, -v.y);
}

float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
    let world_cm = ninja_snow_ue(position) * 2.54;
    let n = ninja_snow_ue(normal);
    if ((ninja_snow_composite_mode())) {

        let tile = ninja_snow_composite_tile_uvs(world_cm.xy);
        let offset_cm = ninja_snow_composite_wpo_cm(
            snowflow_field_1, snowflow_field_sampler, tile.xy, n);
        return ninja_snow_jka(offset_cm) / 2.54;
    }
    let tile = ninja_snow_humpy1_tile_uvs(world_cm.xy);
    let offset_cm = ninja_snow_humpy1_wpo_cm(snowflow_field_1, snowflow_field_sampler, tile.xy, n);
    return ninja_snow_jka(offset_cm) / 2.54;
}

NinjaSnowShading ninja_snow_material(float3 position, float3 normal, float3 eye, float3 direction) {
    let world_cm = ninja_snow_ue(position) * 2.54;
    let n = normalize(ninja_snow_ue(normal));

    let axis = djk_select(float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0), abs(n.x) > 0.9999);
    let tangent = normalize(axis - n * dot(axis, n));
    let frame = transpose(float3x3(tangent, cross(n, tangent), n));
    let world_to_tangent = transpose(frame);
    let view = normalize(ninja_snow_ue(eye - position));
    let sim = (position.xz - surface_deformation.snowflow_params.xy) / surface_deformation.snowflow_params.z;
    let sim_uv = float2(0.5 + sim.x, 0.5 - sim.y);
    let composite = ninja_snow_composite_mode();
    let tile = djk_select(ninja_snow_humpy1_tile_uvs(world_cm.xy), ninja_snow_composite_tile_uvs(world_cm.xy), composite);
    var profile = NINJA_SNOW_HUMPY1;
    if ((composite)) { profile = NINJA_SNOW_COMPOSITE; }
    let input = djk_make_NinjaSnowHumpy1Inputs(
        sim_uv, ddx(sim_uv), ddy(sim_uv),
        tile.xy, ddx(tile.xy), ddy(tile.xy),
        tile.zw, ddx(tile.zw), ddy(tile.zw),
        world_cm, ddx(world_cm), ddy(world_cm),
        view, ninja_snow_ue(direction), n, mul(world_to_tangent, view),
        world_to_tangent, 1.0, djk_select(0.0, 1.0, composite), 1.0,
        composite, surface_deformation.snowflow_header.y != 0u
    );
    var snow = ninja_snow_surface_shade(
        snowflow_field_0, stock_footstep_sampler,
        snowflow_field_1, snowflow_field_sampler,
        stock_footstep_l, snowflow_field_sampler,
        stock_footstep_r, snowflow_field_sampler, input, profile
    );
    if ((composite)) {
        snow = ninja_snow_composite_material(snow, n);
    }
    let perturbed = normalize(ninja_snow_jka(mul(frame, snow.normal_raw)));
    if ((composite)) {

        return djk_make_NinjaSnowShading(snow.base_color / profile.color_high, perturbed,
            clamp(snow.roughness_raw, 0.02, 1.0));
    }
    
    let weight = ninja_snow_weight(position);
    let color_scale = lerp(float3(1.0), snow.base_color / profile.color_high, weight);
    return djk_make_NinjaSnowShading(color_scale, normalize(lerp(normal, perturbed, weight)), clamp(snow.roughness_raw, 0.02, 1.0));
}
