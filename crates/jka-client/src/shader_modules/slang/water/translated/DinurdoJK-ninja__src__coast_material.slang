// WP04 translated source fragment: DinurdoJK-ninja/src/coast_material.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.











struct NinjaCoastFrame {
    float clamp_cm;
    float sim_z_cm;
    float2 tile_rotation;
};struct NinjaCoastMaterial {
    float3 base_color;
    float3 emissive;
    float3 normal;
    float roughness;
    float opacity;
    float specular;
    float refraction;
    float2 sim_velocity;
    float tile_density;
};struct NinjaCoastVolume {
    float3 scattering;
    float3 absorption;
    float phase;
    float3 color_scale;
};float ninja_coast_pow(float x, float y) { return pow(max(x, 0.0), y); }
float3 ninja_coast_pow3(float3 x, float y) { return pow(max(x, float3(0.0)), float3(y)); }

float ninja_coast_signed_pow(float x, float y) { return sign(x) * pow(abs(x), y); }






float ninja_coast_nearest_surface_cm(float3 world_cm, float4 bed, NinjaCoastFrame f) {
    if (bed.w < 0.5) { return 1.0e4; }
    let nz = sqrt(max(1.0 - dot(bed.yz, bed.yz), 1.0e-4));
    return (world_cm.z - (f.clamp_cm + bed.x)) * nz;
}



float2 ninja_coast_tile_frame(float2 world_xy_cm, NinjaCoastFrame f) {
    let c = f.tile_rotation;
    return float2(c.x * world_xy_cm.x + c.y * world_xy_cm.y, -c.y * world_xy_cm.x + c.x * world_xy_cm.y);
}
float2 ninja_coast_tile1_uv(float2 world_xy_cm, float time, NinjaCoastFrame f) {
    return ninja_coast_tile_frame(world_xy_cm, f) * 0.0001 + float2(-0.03, 0.03) * time; 
}
float2 ninja_coast_tile2_uv(float2 world_xy_cm, float time, NinjaCoastFrame f) {
    return ninja_coast_tile_frame(world_xy_cm, f) * 0.0001 * 1.4 + float2(0.01, 0.04) * time; 
}

float ninja_coast_tile_camera_fade(float camera_cm) {
    return saturate((camera_cm - 2000.0) / 2000.0 * 2.0);
}



float ninja_coast_tile_density(float t1_r, float t2_r, float camera_cm) {
    let combined = ninja_coast_pow(t1_r + 0.5 * ninja_coast_pow(t2_r, 0.2), 8.0) * 0.5;
    return combined * ninja_coast_tile_camera_fade(camera_cm);
}









float3 ninja_coast_wpo_cm(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> painter, Texture2D<float4> terrain, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 mesh_cm, float3 eye_cm, float time, NinjaCoastFrame f, bool tile_map) {
    let n = float3(0.0, 0.0, 1.0); 
    let v = wp_sample_level(vd, clamp_sampler, uv, 0.0);
    let pressure = wp_sample_level(pd, clamp_sampler, uv, 0.0).r; 
    
    let height_field = wp_sample_level(painter, clamp_sampler, uv, 0.0).a * 100.0;
    let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
    
    let kill_min = 10000.0 - f.sim_z_cm; 
    let below = 1.0 - smoothstep(kill_min, kill_min + 20.0, height_field);
    
    
    let above = select(10000.0 < mesh_cm.z, 1.0, 0.0);
    let dynamic_max = max(below, above) * (max(ninja_coast_nearest_surface_cm(mesh_cm, bed, f), 0.0) * 0.5);
    
    let distort = clamp(n * (ninja_coast_signed_pow(1.0 - pressure, 1.0) * 10.0) + n * 10.0,
        float3(-200.0), float3(dynamic_max - 14.0)); 
    let mesh = n * (-20.0 * ninja_coast_pow(1.0 - v.b, 1.0)) - distort; 
    
    let camera = distance(mesh_cm, eye_cm);
    var tile = float3(0.0);
    if (tile_map) {
        let t1 = wp_sample_level(tile1, wrap_sampler, ninja_coast_tile1_uv(mesh_cm.xy, time, f), 0.0).r;
        let t2 = wp_sample_level(tile2, wrap_sampler, ninja_coast_tile2_uv(mesh_cm.xy, time, f), 0.0).r;
        tile = clamp(n * (20.0 * ninja_coast_signed_pow(ninja_coast_tile_density(t1, t2, camera), 0.4)),
            float3(-100.0), float3(100.0)); 
    }
    
    let motion = float3(v.rg * -2.0, length(v.rg) * -2.0);
    let distorted = (mesh + tile) * n - motion;
    
    return distorted + n * (height_field - (mesh_cm.z - f.sim_z_cm));
}


float3 ninja_coast_flatten_normal(float3 n, float flatness) {
    return lerp(n, float3(0.0, 0.0, 1.0), flatness);
}
float3 ninja_coast_blend_normals(float3 base, float3 additional) {
    let b = float3(base.xy, base.z + 1.0);
    let a = float3(-additional.xy, additional.z);
    return normalize(b * dot(b, a) - b.z * a);
}

NinjaRiverFlowParams ninja_coast_flow_params() {
    return NinjaRiverFlowParams(
        0.35, 
        0.8,  
        30.0, 
        float2(1.0, 1.0),
        float2(0.0, 0.01), 
        5.0,  
        0.0,  
        1.0,  
        1.2,  
        80.0, 
        1.0,  
        -0.5, 
        -0.25 
    );
}


NinjaRiverFlowResolved ninja_coast_flow_resolved() {
    return NinjaRiverFlowResolved(1.0, false, 1.0, 1.0, 0.5, 1.0, 0.5, 0.0, float3(0.002), false);
}
NinjaRiverColorParams ninja_coast_color_params() {
    return NinjaRiverColorParams(1.0, 2.0, 5.0, 1.0, 5.0, 100.0, 0.5, 1.0,
        0.2, 1.0, 0.02, 1.7, 10.0, 2000.0, 0.5, 2.0, 8.0);
}








static const uint NINJA_COAST_LITE_FLOW = 128u;
static const uint NINJA_COAST_LITE_TILE_NORMALS = 256u;

static const uint NINJA_COAST_PROBE_TILE_DENSITY = 512u;
static const uint NINJA_COAST_PROBE_ROUGHNESS_MAP = 1024u;

static const uint NINJA_COAST_LITE_NO_TILE_MAP = 2048u;

NinjaCoastMaterial ninja_coast_shade(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> terrain, Texture2D<float4> flow_map, Texture2D<float4> roughness_map, Texture2D<float4> tile1, Texture2D<float4> tile2, SamplerState clamp_sampler, SamplerState wrap_sampler, float2 uv, float3 world_cm, float3 eye_cm, float pixel_depth_cm, float time, float two_sided_sign, NinjaCoastFrame f, float share, uint lite, float tile_gain, float open_crest) {
    
    
    
    
    var vd_s = float4(0.0);
    var pd_s = float4(0.0);
    var nearest = 1.0e4;
    var sim_raw = float3(0.0, 0.0, 1.0);
    if (share > 0.0) {
        vd_s = wp_sample_level(vd, clamp_sampler, uv, 0.0);
        pd_s = wp_sample_level(pd, clamp_sampler, uv, 0.0);
        let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
        nearest = lerp(1.0e4, ninja_coast_nearest_surface_cm(world_cm, bed, f), share);
        
        
        sim_raw = ninja_river_height_normal_level(pd, clamp_sampler, uv, 0.001, -10.0, float4(0.0, 1.0, 0.0, 0.0));
    }
    let sim = ninja_river_sim_channels(vd_s * share, pd_s * share, 0.0);
    let camera = distance(world_cm, eye_cm);
    let uv1 = ninja_coast_tile1_uv(world_cm.xy, time, f);
    let uv2 = ninja_coast_tile2_uv(world_cm.xy, time, f);
    var t1_r = 0.3;
    var t2_r = 0.3;
    if ((lite & (NINJA_COAST_PROBE_TILE_DENSITY | NINJA_COAST_LITE_NO_TILE_MAP)) == 0u) {
        t1_r = wp_sample(tile1, wrap_sampler, uv1).r;
        t2_r = wp_sample(tile2, wrap_sampler, uv2).r;
    }
    
    var tile_density = ninja_coast_tile_density(t1_r, t2_r, camera) * tile_gain;
    if ((lite & NINJA_COAST_LITE_NO_TILE_MAP) != 0u) { tile_density = 0.0; }
    
    let density = min(sim.density + tile_density, 1.0);
    
    
    let df_ratio = select(nearest <= 0.0, select(nearest == 0.0, 1.0, 0.0), saturate(8.0 / nearest));
    let distance_field = min(ninja_coast_pow(df_ratio, 2.0) * 5.0, 8.0);
    let flow_density = max(density, distance_field); 

    let p = ninja_coast_flow_params();
    let r = ninja_coast_flow_resolved();
    let phases = ninja_river_flow_phases(ninja_river_flow_base_uv(world_cm.xy, time, p, r), time,
        sim.velocity, flow_density, p, r);
    var raw = wp_sample_level(flow_map, wrap_sampler, float2(0.5), 32.0).rgb;
    if ((lite & NINJA_COAST_LITE_FLOW) == 0u) { raw = ninja_river_flow_raw(flow_map, wrap_sampler, phases); }
    
    let divergence_mask = saturate((1.0 - ninja_coast_pow(saturate(-sim.divergence), 0.1)) * 4.0);
    let pressure_mask = ninja_coast_pow(saturate(sim.pressure * 0.25), 4.0);
    let camera_mask = ninja_coast_pow(1.0 - saturate((camera - 10000.0) / 10000.0), 0.5);
    let flow = ninja_river_flow_density(raw, flow_density, density, p, r,
        divergence_mask * pressure_mask * camera_mask);

    
    let sim_normal = float3(sim_raw.xy * share, sim_raw.z);
    
    
    
    
    
    let tile_fade = lerp(1.0, ninja_coast_tile_camera_fade(camera), share);
    var tile_normal = float3(0.0, 0.0, 1.5) * tile_fade;
    if ((lite & NINJA_COAST_LITE_TILE_NORMALS) == 0u) {
        let n1 = ninja_river_height_normal(tile1, wrap_sampler, uv1, 0.002, 14.0, float4(1.0, 0.0, 0.0, 0.0));
        let n2 = ninja_river_height_normal(tile2, wrap_sampler, uv2, 0.002, 14.0, float4(1.0, 0.0, 0.0, 0.0));
        tile_normal = (n1 + n2 * 0.5) * tile_fade;
    }
    let terms = ninja_river_normal_terms(sim_normal, tile_normal, flow, sim.velocity, p, 2.0);
    
    let normal = ninja_coast_blend_normals(ninja_coast_flatten_normal(terms.combined, terms.flatten_amount),
        terms.additional) * two_sided_sign;

    
    let c = ninja_coast_color_params();
    var rough_tex = float4(0.3);
    if ((lite & NINJA_COAST_PROBE_ROUGHNESS_MAP) == 0u) {
        rough_tex = wp_sample(roughness_map, wrap_sampler, world_cm.xy * 0.0001 * 0.4); 
    }
    
    let boost = max(1.0 - saturate((camera - 10000.0) / 5000.0), 0.1)
        * ninja_coast_pow(saturate((camera - 2000.0) / 2000.0), 2.0)
        * (20.0 * (tile_density * raw.b)) * saturate(ninja_coast_pow3(rough_tex.rgb, 1.2) * 2.0);
    
    
    
    
    
    
    var open_boost = float3(0.0);
    var open_body = 0.0;
    if (open_crest > 0.0) {
        open_body = saturate(open_crest * 0.25);
        let lace = saturate(raw.b * 2.0) * saturate(ninja_coast_pow3(rough_tex.rgb, 1.2) * 6.0);
        open_boost = 20.0 * open_crest * lace + float3(open_body);
    }
    
    let edge = ninja_river_edge_mask(uv, 1.0, 1.0, 1.0, 1.0);
    let wet_foam = ninja_river_wetmap_foam(sim.wetmap, raw.b, edge, nearest, c.foam_color,
        c.foam_detail_pow, c.foam_detail_mult);
    
    let near = 1.0 - saturate((camera - c.color_velocity_fade_distance_cm) / c.color_velocity_fade_distance_cm);
    let proximity = min(5.0 * saturate(1.0 / max(nearest, 1.0e-6)), 1.0); 
    let velocity_tint = near * proximity * min(ninja_coast_pow(abs(sim.velocity.x * sim.velocity.y),
        c.color_velocity_pow) * c.color_velocity_mult, c.color_velocity_clamp);
    
    let amplified = ninja_river_velocity_flow_color(sim, flow.masked.b, c);
    let body = float3(0.6) * (amplified * (ninja_coast_pow(density, c.color_pow) * c.color_mult));
    let raw_color = float3(boost) + float3(wet_foam) + float3(velocity_tint) + body + open_boost; 

    
    
    
    let detail = min(ninja_coast_pow(max(normal.x, rough_tex.r), 1.0), 0.16)
        * saturate(pixel_depth_cm * (0.01 / 70.0));
    let surface_roughness = min(flow.masked.b * 0.4, 0.3) + max(tile_density * 0.02 + detail + 0.03, -999.0);
    let roughness = min(max(sim.density * 0.05, surface_roughness), two_sided_sign);

    
    
    var opacity = (1.0 - proximity) * ((min(ninja_coast_pow(density, 0.7), 1.0) - 0.5) * 0.5);
    
    
    opacity = max(opacity, max(saturate(max(open_boost.r, max(open_boost.g, open_boost.b)) * 0.5 - 0.3) * 0.8 / 0.7,
        open_body * 0.25));
    
    return NinjaCoastMaterial(saturate(raw_color), raw_color * 0.025, normal,
        saturate(roughness), saturate(opacity), 0.5, ninja_coast_refraction_ior(normal, density, camera),
        sim.velocity, tile_density);
}







float ninja_coast_refraction_ior(float3 normal, float density, float camera_cm) {
    let fade = 1.0 - saturate((camera_cm - 2000.0) / 2000.0);
    let source = ninja_coast_pow(normal.x * normal.y, 0.25) * fade + fade * density; 
    return source * (0.01 * fade) + max(1.0, 1.0 - fade);
}



struct NinjaCoastCaustics {
    float2 flow_uv;
    float divergence;
    float shallow;
    float tile_mask;
    float fade;
};NinjaCoastCaustics ninja_coast_caustics_inputs(Texture2D<float4> pd, SamplerState clamp_sampler, float2 uv, float3 world_cm, float3 eye_cm, float pixel_depth_cm, float scene_depth_cm, float extent_cm, NinjaCoastMaterial m, float share) {
    let behind = pixel_depth_cm - scene_depth_cm;                   
    let camera_vector = normalize(eye_cm - world_cm);               
    let projected = camera_vector * behind + world_cm;              
    
    let pd_uv = uv + (projected.xy - world_cm.xy) / extent_cm + float2(0.1 * (m.refraction - 1.0));
    var divergence = 0.0;
    if (share > 0.0) { divergence = wp_sample_level(pd, clamp_sampler, pd_uv, 0.0).g * share; }
    
    let tile_refraction = 0.002 * m.tile_density * 0.1;
    
    let flow_uv = projected.xy * 0.003 + float2(ninja_coast_pow(tile_refraction, 0.8) + 0.1 * divergence);
    
    let shallow = saturate((1.0 - pow(0.1, 0.01)) * abs(behind));
    let fade = 1.0 - saturate((distance(world_cm, eye_cm) - 3000.0) / 2000.0);
    return NinjaCoastCaustics(flow_uv, divergence, shallow, 1.0 - saturate(tile_refraction * 10.0), fade);
}











float3 ninja_coast_color_scale(Texture3D<float4> caustics, SamplerState wrap_sampler, NinjaCoastCaustics c, NinjaCoastMaterial m, float share, float time, float2 ddx, float2 ddy) {
    let base = float3(1.1);
    if (c.fade <= 0.0) { return base; }
    let strength = -0.5 * clamp(m.sim_velocity * share, float2(-3.0), float2(3.0)); 
    let phase0 = frac(time);
    let phase1 = frac(time + 0.5);
    let offset = float3(-0.05, 0.0, 1.2) * time;
    let uv0 = (c.flow_uv + strength * (phase0 - 0.5) + float2(1.0)) * 0.5;
    let uv1 = (c.flow_uv + strength * (phase1 - 0.5) + float2(1.0)) * 0.5;
    let gx = float3(ddx * 0.5, 0.0);
    let gy = float3(ddy * 0.5, 0.0);
    let a = wp_sample_grad(caustics, wrap_sampler, float3(uv0, 0.0) + offset, gx, gy).rgb;
    let b = wp_sample_grad(caustics, wrap_sampler, float3(uv1, 0.0) + offset, gx, gy).rgb;
    let flow = lerp(a, b, abs((phase0 - 0.5) * 2.0));
    let tile = flow * 2.0 * c.tile_mask + float3(4.0 * c.divergence);
    return base + max(tile * c.shallow, float3(-0.1)) * c.fade;
}




NinjaCoastVolume ninja_coast_volume() {
    return NinjaCoastVolume(float3(0.0005), 0.0048 * float3(1.0, 0.168087, 0.234213),
        0.0, float3(1.1));
}


