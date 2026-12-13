

float rt_tc_stretch_wave(uint kind, float phase) {
let x = frac(phase);
    if ((kind == 0u)) { return sin(x * 6.28318530718); }
    if ((kind == 1u)) { return djk_select(djk_select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if ((kind == 2u)) { return djk_select(-1.0, 1.0, x < 0.5); }
    if ((kind == 3u)) { return x; }
    if ((kind == 4u)) { return 1.0 - x; }
    
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}


int rt_alpha_repeat_coord(int value, int size) {
let remainder = value % size;
    return djk_select(remainder + size, remainder, remainder >= 0);
}


float4 rt_rgba_texel(RtAlphaTexture djk_texture, int x, int y) {
let width = max(int(djk_texture.values.y), 1);
    let height = max(int(djk_texture.values.z), 1);
    var sx = x;
    var sy = y;
    if (((djk_texture.values.w & 1u) != 0u)) {
        sx = clamp(sx, 0, width - 1);
        sy = clamp(sy, 0, height - 1);
    } else {
        sx = rt_alpha_repeat_coord(sx, width);
        sy = rt_alpha_repeat_coord(sy, height);
    }
    let index = uint(sy * width + sx);
    if (((djk_texture.values.w & 2u) == 0u)) {
        let packed_alpha = rt_alpha_texels[djk_texture.values.x + index / 4u];
        let alpha = float((packed_alpha >> ((index & 3u) * 8u)) & 0xffu) / 255.0;
        return float4(1.0, 1.0, 1.0, alpha);
    }
    let packed = rt_alpha_texels[djk_texture.values.x + index];
    return float4(
        float(packed & 0xffu), float((packed >> 8u) & 0xffu),
        float((packed >> 16u) & 0xffu), float(packed >> 24u)
    ) / 255.0;
}


float4 rt_sample_rgba(uint texture_index, float2 uv) {
let djk_texture = rt_alpha_textures[texture_index];
    let size = float2(float(max(djk_texture.values.y, 1u)), float(max(djk_texture.values.z, 1u)));
    let sample_position = uv * size - float2(0.5);
    let base = int2(floor(sample_position));
    let fraction = frac(sample_position);
    let a00 = rt_rgba_texel(djk_texture, base.x, base.y);
    let a10 = rt_rgba_texel(djk_texture, base.x + 1, base.y);
    let a01 = rt_rgba_texel(djk_texture, base.x, base.y + 1);
    let a11 = rt_rgba_texel(djk_texture, base.x + 1, base.y + 1);
    return lerp(lerp(a00, a10, fraction.x), lerp(a01, a11, fraction.x), fraction.y);
}


float rt_sample_alpha(uint texture_index, float2 uv) {
return rt_sample_rgba(texture_index, uv).a;
}


float2 rt_alpha_generated_uv(RtAlphaMaterial material, float2 base_uv, float2 lightmap_uv, float3 world_position, float3 world_normal) {
var uv = base_uv;
    if ((material.header.x == 1u)) {
        uv = lightmap_uv;
    }
    if ((material.header.x == 2u)) {
        uv = float2(
            dot(world_position, material.vector_s.xyz),
            dot(world_position, material.vector_t.xyz)
        );
    }
    if ((material.header.x == 3u)) {
        let n = normalize(world_normal);
        let view = normalize(camera.camera_pos_time.xyz - world_position);
        let reflected = reflect(-view, n);
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    let time = min(camera.camera_pos_time.w - material.params.w, djk_select(3.402823e38, material.vector_t.w, material.vector_t.w > 0.0));
    for (var i = 0u; i < 4u; i = i + 1u) {
        if ((i >= material.header.y)) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            
            
            
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if ((kind == 2u)) {
            uv = uv * a.yz;
        }
        if ((kind == 3u)) {
            
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        }
        if ((kind == 4u)) {
            uv = float2(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if ((kind == 6u)) {
            let value = a.y + a.z * rt_tc_stretch_wave(uint(b.y + 0.5), djk_select(a.w + time*b.x, (time+a.w)*b.x, uint(b.y + 0.5) == 5u));
            if ((abs(value) > 1.0e-6)) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if ((kind == 5u)) {
            
            
            
            let now = a.w + time * b.x;
            let wave = float2(
                sin((now + (world_position.x + world_position.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_position.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}


bool rt_alpha_candidate_blocks(RayIntersection candidate) {
let geometry_index = candidate.instance_custom_data + candidate.geometry_index;
    let geometry = rt_alpha_geometries[geometry_index];
    let material = rt_alpha_materials[geometry.values.z];
    
    
    if ((material.djk_texture.y != 0u)) { return material.djk_texture.z != 0u; }
    let first_index = geometry.values.y + candidate.primitive_index * 3u;
    let first_vertex = geometry.values.x;
    let i0 = first_vertex + rt_alpha_indices[first_index];
    let i1 = first_vertex + rt_alpha_indices[first_index + 1u];
    let i2 = first_vertex + rt_alpha_indices[first_index + 2u];
    let v0 = rt_alpha_vertices[i0];
    let v1 = rt_alpha_vertices[i1];
    let v2 = rt_alpha_vertices[i2];
    let bary = float3(
        1.0 - candidate.barycentrics.x - candidate.barycentrics.y,
        candidate.barycentrics.x,
        candidate.barycentrics.y
    );
    let object_position = v0.position_u.xyz * bary.x
        + v1.position_u.xyz * bary.y
        + v2.position_u.xyz * bary.z;
    let object_normal = v0.normal_v.xyz * bary.x
        + v1.normal_v.xyz * bary.y
        + v2.normal_v.xyz * bary.z;
    let base_uv = float2(
        v0.position_u.w * bary.x + v1.position_u.w * bary.y + v2.position_u.w * bary.z,
        v0.normal_v.w * bary.x + v1.normal_v.w * bary.y + v2.normal_v.w * bary.z
    );
    let lightmap_uv = v0.lightmap_alpha.xy * bary.x
        + v1.lightmap_alpha.xy * bary.y
        + v2.lightmap_alpha.xy * bary.z;
    let vertex_alpha = v0.lightmap_alpha.z * bary.x
        + v1.lightmap_alpha.z * bary.y
        + v2.lightmap_alpha.z * bary.z;
    let world_position = mul(float4(object_position, 1.0), candidate.object_to_world);
    let world_normal = mul(float4(object_normal, 0.0), candidate.object_to_world);
    let uv = rt_alpha_generated_uv(material, base_uv, lightmap_uv, world_position, world_normal);
    var alpha_multiplier = material.color.a;
    
    
    if (((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        alpha_multiplier *= vertex_alpha;
    } else if (((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        alpha_multiplier *= (1.0 - vertex_alpha);
    }
    let alpha = rt_sample_alpha(material.djk_texture.x, uv) * alpha_multiplier;
    return djk_select(alpha >= material.params.x, alpha < -material.params.x, material.params.x < 0.0);
}
