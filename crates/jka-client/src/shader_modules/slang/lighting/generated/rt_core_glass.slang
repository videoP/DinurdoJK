// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
struct RayIntersection { uint instance_custom_data; uint geometry_index; uint primitive_index; float2 barycentrics; float3x4 object_to_world; };
float rt_tc_stretch_wave(uint kind, float phase) {
    let x = frac(phase);
    if (kind == 0u) { return sin(x * 6.28318530718); }
    if (kind == 1u) { return select(x < 0.25, 4.0*x, select(x >= 0.75, 4.0*x - 4.0, 2.0 - 4.0*x)); }
    if (kind == 2u) { return select(x < 0.5, 1.0, -1.0); }
    if (kind == 3u) { return x; }
    if (kind == 4u) { return 1.0 - x; }
    
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}

float rt_rand_f(inout uint state) {
    state = state * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return float((word >> 22u) ^ word) * asfloat(0x2f800004u);
}

uint rt_sample_count() {
    return uint(clamp(lighting_settings.map_ambient.w, 1.0, 4.0));
}

uint rt_local_sample_count(PointLight light) {

    let finite_transient = light.shadow.w >= 0.5
        && (light.emitter.w < -0.5 || light.shadow.z > 1.0e-4);
    return select(finite_transient, rt_sample_count(), 1u);
}

uint rt_emitter_seed(VertexOut input) {
    let pixel = uint2(max(input.clip_position.xy, float2(0.0)));
    return (pixel.x + pixel.y * max(lighting_settings.values.z, 1u)) ^ (camera.render_flags.w * 3266489917u);
}

PointLight rt_sample_local_emitter(PointLight light, VertexOut input, uint light_index, uint sample_index, uint sample_count) {
    return rt_sample_local_emitter_seed(light, input, light_index, sample_index, sample_count, rt_emitter_seed(input));
}

PointLight rt_sample_local_emitter_seed(PointLight light, VertexOut input, uint light_index, uint sample_index, uint sample_count, uint seed) {

    let is_transient = light.shadow.w >= 0.5;
    let is_segment = is_transient && light.emitter.w < -0.5;
    let is_spot = is_transient && light.emitter.w > 2.5;
    let source_radius = select(is_transient, max(light.shadow.z, 0.0), 0.0);
    if (!is_segment && source_radius <= 1.0e-4) {
        return light;
    }

    var rng = seed ^ (light_index * 2246822519u);
    rng ^= sample_index * 668265263u;

    var sampled = light;
    if (is_segment) {
        
        let sample_t = (float(sample_index) + rt_rand_f(rng)) / float(sample_count);
        sampled.position_radius = float4(
            light.position_radius.xyz + light.emitter.xyz * (2.0 * sample_t - 1.0),
            light.position_radius.w
        );
    }

    if (source_radius > 1.0e-4) {

        let to_center = sampled.position_radius.xyz - input.world_position;
        let distance_squared = dot(to_center, to_center);
        if (distance_squared > 1.0e-8) {

            let disk_normal = select(is_spot, normalize(light.emitter.xyz), to_center * rsqrt(distance_squared));
            let helper = select(abs(disk_normal.z) > 0.95, float3(0.0, 1.0, 0.0), float3(0.0, 0.0, 1.0));
            let tangent = normalize(cross(helper, disk_normal));
            let bitangent = cross(disk_normal, tangent);
            let u = rt_rand_f(rng);
            let v = rt_rand_f(rng);
            let disk_radius = source_radius * sqrt(u);
            let phi = v * 6.28318530717958647692;
            sampled.position_radius = float4(
                sampled.position_radius.xyz
                    + tangent * (disk_radius * cos(phi))
                    + bitangent * (disk_radius * sin(phi)),
                sampled.position_radius.w
            );
        }
    }

    if (!is_spot) {
        sampled.emitter = float4(0.0);
        sampled.shape = float4(0.0);
    }

    sampled.shadow.z = 0.0;
    sampled.color_intensity = float4(light.color_intensity.rgb / float(sample_count), light.color_intensity.a);
    return sampled;
}

int rt_alpha_repeat_coord(int value, int size) {
    let remainder = value % size;
    return select(remainder >= 0, remainder, remainder + size);
}

float4 rt_rgba_texel(RtAlphaTexture tex_record, int x, int y) {
    let width = max(int(tex_record.values.y), 1);
    let height = max(int(tex_record.values.z), 1);
    var sx = x;
    var sy = y;
    if ((tex_record.values.w & 1u) != 0u) {
        sx = clamp(sx, 0, width - 1);
        sy = clamp(sy, 0, height - 1);
    } else {
        sx = rt_alpha_repeat_coord(sx, width);
        sy = rt_alpha_repeat_coord(sy, height);
    }
    let index = uint(sy * width + sx);
    if ((tex_record.values.w & 2u) == 0u) {
        let packed_alpha = rt_alpha_texels[tex_record.values.x + index / 4u];
        let alpha = float((packed_alpha >> ((index & 3u) * 8u)) & 0xffu) / 255.0;
        return float4(1.0, 1.0, 1.0, alpha);
    }
    let packed = rt_alpha_texels[tex_record.values.x + index];
    return float4(
        float(packed & 0xffu), float((packed >> 8u) & 0xffu),
        float((packed >> 16u) & 0xffu), float(packed >> 24u)
    ) / 255.0;
}

float4 rt_sample_rgba(uint texture_index, float2 uv) {
    let tex_record = rt_alpha_textures[texture_index];
    let size = float2(float(max(tex_record.values.y, 1u)), float(max(tex_record.values.z, 1u)));
    let sample_position = uv * size - float2(0.5);
    let base = int2(floor(sample_position));
    let fraction = frac(sample_position);
    let a00 = rt_rgba_texel(tex_record, base.x, base.y);
    let a10 = rt_rgba_texel(tex_record, base.x + 1, base.y);
    let a01 = rt_rgba_texel(tex_record, base.x, base.y + 1);
    let a11 = rt_rgba_texel(tex_record, base.x + 1, base.y + 1);
    return lerp(lerp(a00, a10, fraction.x), lerp(a01, a11, fraction.x), fraction.y);
}

float rt_sample_alpha(uint texture_index, float2 uv) {
    return rt_sample_rgba(texture_index, uv).a;
}

float2 rt_alpha_generated_uv(RtAlphaMaterial material, float2 base_uv, float2 lightmap_uv, float3 world_position, float3 world_normal) {
    var uv = base_uv;
    if (material.header.x == 1u) {
        uv = lightmap_uv;
    }
    if (material.header.x == 2u) {
        uv = float2(
            dot(world_position, material.vector_s.xyz),
            dot(world_position, material.vector_t.xyz)
        );
    }
    if (material.header.x == 3u) {
        let n = normalize(world_normal);
        let view = normalize(camera.camera_pos_time.xyz - world_position);
        let reflected = reflect(-view, n);
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    let time = min(camera.camera_pos_time.w - material.params.w, select(material.vector_t.w > 0.0, material.vector_t.w, 3.402823e38));
    for (uint i = 0u; i < 4u; i = i + 1u) {
        if (i >= material.header.y) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if (kind == 1u) {

            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if (kind == 2u) {
            uv = uv * a.yz;
        }
        if (kind == 3u) {
            
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        }
        if (kind == 4u) {
            uv = float2(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if (kind == 6u) {
            let value = a.y + a.z * rt_tc_stretch_wave(uint(b.y + 0.5), select(uint(b.y + 0.5) == 5u, (time+a.w)*b.x, a.w + time*b.x));
            if (abs(value) > 1.0e-6) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if (kind == 5u) {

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

    if (material.tex_record.y != 0u) { return material.tex_record.z != 0u; }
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
    let world_position = mul(candidate.object_to_world, float4(object_position, 1.0));
    let world_normal = mul(candidate.object_to_world, float4(object_normal, 0.0));
    let uv = rt_alpha_generated_uv(material, base_uv, lightmap_uv, world_position, world_normal);
    var alpha_multiplier = material.color.a;

    if ((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        alpha_multiplier *= vertex_alpha;
    } else if ((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        alpha_multiplier *= (1.0 - vertex_alpha);
    }
    let alpha = rt_sample_alpha(material.tex_record.x, uv) * alpha_multiplier;
    return select(material.params.x < 0.0, alpha < -material.params.x, alpha >= material.params.x);
}

float3 rt_candidate_glass_throughput(RayIntersection candidate) {
    let geometry_index = candidate.instance_custom_data + candidate.geometry_index;
    let geometry = rt_alpha_geometries[geometry_index];
    let material = rt_alpha_materials[geometry.values.z];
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
    let world_position = mul(candidate.object_to_world, float4(object_position, 1.0));
    let world_normal = mul(candidate.object_to_world, float4(object_normal, 0.0));
    let uv = rt_alpha_generated_uv(material, base_uv, lightmap_uv, world_position, world_normal);
    var alpha_multiplier = material.color.a;

    if ((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        alpha_multiplier *= vertex_alpha;
    } else if ((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        alpha_multiplier *= (1.0 - vertex_alpha);
    }
    let sampled = rt_sample_rgba(material.tex_record.x, uv);
    let alpha = clamp(sampled.a * alpha_multiplier, 0.0, 1.0);

    let opacity = select(alpha >= 0.98 || material.tex_record.z != 0u, 0.25, alpha);
    let srgb = clamp(sampled.rgb, float3(0.0), float3(1.0));
    let linear = select(srgb > float3(0.04045), pow((srgb + 0.055) / 1.055, float3(2.4)), srgb / 12.92);
    return clamp(linear * material.color.rgb, float3(0.0), float3(1.0)) * (1.0 - opacity);
}

float rt_trace_shadow_visibility(float3 origin, float3 direction_to_light, float max_distance) {
    return rt_trace_shadow_query(origin, direction_to_light, max_distance, false).x;
}

float ray_traced_local_shadow_visibility(PointLight light, float3 world_position, float3 normal) {

    if (!ENABLE_LOCAL_SHADOWS || camera.render_flags.x != 0u || light.shadow.w < 0.5) {
        return 1.0;
    }
    let delta = light.position_radius.xyz - world_position;
    let distance_squared = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if (distance_squared <= 1e-8 || distance_squared >= radius * radius) {
        return 1.0;
    }
    let direction = delta * rsqrt(distance_squared);

    let ndotl = max(dot(normal, direction), 0.0);
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        let scalar = q3map_light_scalar(light, sqrt(distance_squared), q3map_surface_angle(light, ndotl));
        if (!q3map_fast_contribution_visible(scalar)) {
            return 1.0;
        }
    } else if (ndotl <= 0.0 || light.color_intensity.a == 0.0) {
        return 1.0;
    }
    if (emitter_visibility(light, direction) <= 0.0) {
        return 1.0;
    }
    return rt_trace_local_visibility(light, world_position, normal);
}

float rt_trace_local_visibility(PointLight light, float3 world_position, float3 normal) {
    let delta = light.position_radius.xyz - world_position;
    let distance_squared = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if (distance_squared <= 1e-8 || distance_squared >= radius * radius) { return 1.0; }
    let direction = delta * rsqrt(distance_squared);
    let surface_normal = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let oriented_normal = select(dot(surface_normal, direction) >= 0.0, surface_normal, -surface_normal);

    let origin = world_position + oriented_normal * min(0.5, sqrt(distance_squared) * 0.25);
    let to_emitter = light.position_radius.xyz - origin;
    let distance = length(to_emitter);
    if (distance <= 0.5) {
        return 1.0;
    }
    return rt_trace_shadow_visibility(origin, to_emitter / distance, distance - 0.25);
}

float3 rt_trace_shadow_query(float3 origin, float3 direction_to_light, float max_distance, bool colored) {
    if (max_distance <= 0.25) { return float3(1.0); }
    RayQuery<RAY_FLAG_NONE> query;
    let ray_flags = select(colored, 0x200u, 0x204u);
    RayDesc ray; ray.Origin=origin; ray.Direction=direction_to_light; ray.TMin=0.25; ray.TMax=max_distance;
    query.TraceRayInline(rt_shadow_scene, ray_flags, 0x03u, ray);
    var throughput = float3(1.0);
    while (true) {
        let has_candidate = query.Proceed();
        if (!has_candidate) { break; }
        if (query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE) {
            RayIntersection candidate;
            candidate.instance_custom_data=query.CandidateInstanceID();
            candidate.geometry_index=query.CandidateGeometryIndex();
            candidate.primitive_index=query.CandidatePrimitiveIndex();
            candidate.barycentrics=query.CandidateTriangleBarycentrics();
            candidate.object_to_world=query.CandidateObjectToWorld3x4();
            let geometry = rt_alpha_geometries[candidate.instance_custom_data + candidate.geometry_index];
            let material = rt_alpha_materials[geometry.values.z];
            if (colored && material.tex_record.y != 0u) {
                throughput *= rt_candidate_glass_throughput(candidate);
                if (all(throughput < float3(0.001))) {
                    throughput = float3(0.0);
                    query.Abort();
                    break;
                }
            } else if (rt_alpha_candidate_blocks(candidate)) {
                query.CommitNonOpaqueTriangleHit();
                query.Abort();
            }
        }
    }
    let hit = query.CommittedStatus();
    return select(hit != COMMITTED_NOTHING, float3(0.0), throughput);
}

float3 rt_trace_shadow_throughput(float3 origin, float3 direction_to_light, float max_distance) {
    return rt_trace_shadow_query(origin, direction_to_light, max_distance, true);
}

float3 rt_local_shadow_rgb(PointLight light, float3 world_position, float3 normal) {

    let colored = (lighting_settings.feature_flags.z & 0x200u) != 0u;
    if (!ENABLE_LOCAL_SHADOWS || camera.render_flags.x != 0u || light.shadow.w < 0.5) { return float3(1.0); }
    let delta = light.position_radius.xyz - world_position;
    let distance_sq = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if (distance_sq <= 1e-8 || distance_sq >= radius * radius) { return float3(1.0); }
    let distance = sqrt(distance_sq);
    let direction = select(colored, delta / distance, delta * rsqrt(distance_sq));
    let ndotl = max(dot(normal, direction), 0.0);
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        let scalar = q3map_light_scalar(light, distance, q3map_surface_angle(light, ndotl));
        if (!q3map_fast_contribution_visible(scalar)) { return float3(1.0); }
    } else if (ndotl <= 0.0 || light.color_intensity.a == 0.0) {
        return float3(1.0);
    }
    if (emitter_visibility(light, direction) <= 0.0) { return float3(1.0); }
    let surface_normal = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let oriented = select(dot(surface_normal, direction) >= 0.0, surface_normal, -surface_normal);
    let origin = world_position + oriented * min(0.5, distance * 0.25);
    let to_emitter = light.position_radius.xyz - origin;
    let remaining = length(to_emitter);
    if (remaining <= 0.5) { return float3(1.0); }
    
    let transmission = rt_trace_shadow_query(origin, to_emitter / remaining, remaining - 0.25, colored);
    if (!colored) {
        return transmission;
    }
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return select(any(transmission < float3(0.995)), float3(1.0, 0.05, 0.8), float3(1.0));
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return float3(1.0) - transmission;
    }
    return transmission;
}
