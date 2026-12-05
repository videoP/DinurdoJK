// WP04 source candidate, offline assembled before translation.
// river/mod.rs sparse storage and dispatch composition
#include "../translated/wp04_compat.slang"














struct Parameters {
    uint4 dimensions;
    float4 stepping;
    float4 limits;
    float4 fade;
};[[vk::binding(0, 0)]] ConstantBuffer<Parameters> params : register(b0, space0);
[[vk::binding(2, 0)]] StructuredBuffer<float4> geometry : register(t2, space0); 
struct RenderControls {
    float4 smoothing;
    float4 extension;
};[[vk::binding(5, 0)]] ConstantBuffer<RenderControls> presentation : register(b5, space0);
[[vk::binding(7, 0)]] RWStructuredBuffer<float4> output_surface : register(u7, space0);



struct SourceBox {
    float4 position_angle;
    float4 size_sink;
};struct Boundary {
    float4 times;
    float4 origin;
    uint4 flags;
};[[vk::binding(9, 0)]] StructuredBuffer<SourceBox> source_boxes : register(t9, space0);
[[vk::binding(10, 0)]] ConstantBuffer<Boundary> boundary : register(b10, space0);

float dt_over_dx() { return 1.0 / (params.stepping.x / params.stepping.y); }



[shader("compute")]
[numthreads(8, 8, 1)]
void snapshot_bottom(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let i = index(at);
    store_previous_bottom(i, geometry[i].x);
}


float basic_cubic(float4 v, float t) {
    if (abs(v.z - v.y) < 1.1754943508e-38) { return v.y; }
    let a1 = -1.0 / 3.0 * v.x - 0.5 * v.y + v.z - 1.0 / 6.0 * v.w;
    let a2 = 0.5 * v.x - v.y + 0.5 * v.z;
    let a3 = -1.0 / 6.0 * v.x + 0.5 * v.y - 0.5 * v.z + 1.0 / 6.0 * v.w;
    return a3 * t * t * t + a2 * t * t + a1 * t + v.y;
}

float sample_cubic(float2 sample_index, uint channel) {
    
    
    let dimensions = float2(params.dimensions.xy);
    let unit = (sample_index + 0.5) * (float2(1.0) / dimensions);
    let at = unit * dimensions - 0.5;
    let cell = int2(floor(at));
    if (any(cell < int2(2)) || any(cell >= int2(params.dimensions.xy) - 3)) {
        return bilinear(unit, channel);
    }
    let t = frac(at);
    var rows = float4(0.0);
    var minimum = 3.402823466e+38;
    var maximum = -3.402823466e+38;
    for (var j = 0; j < 4; j++) {
        var values = float4(0.0);
        for (var i = 0; i < 4; i++) {
            let value = read_water(cell + int2(i - 1, j - 1))[channel];
            values[uint(i)] = value;
            minimum = min(value, minimum);
            maximum = max(value, maximum);
        }
        rows[uint(j)] = basic_cubic(values, t.x);
    }
    let value = basic_cubic(rows, t.y);
    if (value < minimum || value > maximum) { return bilinear(unit, channel); }
    return value;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void source_and_sink(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    var water = read_water(at);
    let geo = read_geometry(at);
    if ((boundary.flags.z & 2u) != 0u) {
        
        
        let info = water_info_at(index(at));
        if (geo.y >= 1.0 - 1e-5) {
            water = float4(geo.x, 0.0, 0.0, 0.0);
        } else if (info.z != 0.0) {
            let depth = max(water.y, 0.0);
            let target_depth = clamp(info.x - geo.x, 0.0, params.limits.z);
            let limit = abs(info.z) * boundary.times.x;
            let delta = select(info.z > 0.0, min(max(target_depth - depth, 0.0), limit), -min(max(depth - target_depth, 0.0), limit));
            water.y = max(depth + delta, 0.0);
            water.x = geo.x + water.y;
        }
        write_water(at, water);
        return;
    }
    let position = boundary.origin.xyz + float3((float2(at) + 0.5) * params.stepping.x, 0.0);
    for (var sink = 0u; sink < 2u; sink++) {
        for (var i = 0u; i < boundary.flags.x; i++) {
            let box = source_boxes[i];
            if (uint(box.size_sink.w) != sink) { continue; }
            let local = position - box.position_angle.xyz;
            let axis = float3(0.0, 0.0, sin(box.position_angle.w / 2.0));
            let rotation_w = -cos(box.position_angle.w / 2.0);
            let rotated = local + cross(axis, local) * 2.0 * rotation_w
                + cross(axis, cross(axis, local) * 2.0);
            if (sink == 0u && (boundary.flags.z & 1u) == 0u && all(rotated >= -0.5 * box.size_sink.xyz) && all(rotated <= 0.5 * box.size_sink.xyz)) {
                let source_height = box.position_angle.z + 0.5 * box.size_sink.z;
                if (boundary.origin.w > 0.0) {
                    
                    
                    let current_depth = max(water.y, 0.0);
                    let available = max(source_height - (geo.x + current_depth), 0.0);
                    water.y = current_depth + min(available, boundary.origin.w);
                    water.x = geo.x + water.y;
                } else {
                    
                    water.x = source_height;
                    water.y = water.x - geo.x;
                }
                
                
            }
            if (sink != 0u && water.y > 1e-5) {
                let distance = abs(rotated.y);
                let radius = box.size_sink.x;
                if (distance <= radius) {
                    let info = water_info_at(index(at));
                    let target_height = select(info.y > 1e-5, info.x, geo.x);
                    let blend = smoothstep(0.0, radius, distance);
                    let goal = lerp(target_height, water.x, blend);
                    water.x += boundary.times.y * (goal - water.x) * boundary.times.x;
                    water.y = water.x - geo.x;
                    water.z += 0.1 * boundary.times.y * (blend * water.z - water.z) * boundary.times.x;
                    water.w += 0.1 * boundary.times.y * (blend * water.w - water.w) * boundary.times.x;
                }
            }
        }
    }
    
    
    if (geo.y < 1.0 - 1e-5) {
        for (var i = 0u; i < boundary.flags.x; i++) {
            let box = source_boxes[i];
            if (uint(box.size_sink.w) != 2u) { continue; }
            let offset = position.xy - box.position_angle.xy;
            if (dot(offset, offset) > box.size_sink.x * box.size_sink.x || water.y <= 1e-5) { continue; }
            var removal = water.x - max(box.position_angle.z, geo.x);
            if (removal <= 0.0) { continue; }
            if (box.size_sink.y > 0.0) { removal = min(removal, box.size_sink.y); }
            water.y = max(water.y - removal, 0.0);
            water.x = geo.x + water.y;
        }
    }
    write_water(at, water);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void distribute_overlap(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    
    
    let depth = min(max(wp_input.y, 0.0), params.limits.z);
    write_water(at, float4(read_geometry(at).x + depth, depth, wp_input.zw));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void extrapolate_velocity(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    var w = read_water(at);
    if ((boundary.flags.z & 2u) != 0u && read_geometry(at).y >= 1.0 - 1e-5) {
        write_water(at, w);
        return;
    }
    if ((w.y < 1e-5 && (params.dimensions.w & 1u) != 0u) || read_geometry(at).y > 1.0 - 1e-5) {
        var distance = 65500.0;
        let radius = int(params.dimensions.z);
        for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {
            let n = read_water(at + int2(x, y));
            let d = length(float2(float(x), float(y)));
            
            if (d < distance && n.y > 1e-5 && n.x > w.x && length(n.zw) > 1e-5) {
                w.z = n.z;
                w.w = n.w;
                distance = d;
            }
        }}
    }
    write_water(at, w);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void advect_water(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    let geo = read_geometry(at);
    var w = wp_input;
    if (geo.y < 1.0 - 1e-5 && wp_input.y > params.fade.w) {
        let scale = dt_over_dx() * params.fade.z;
        let vy = 0.25 * (read_water(at + int2(0, 1)).w + read_water(at + int2(-1, 1)).w
                       + read_water(at + int2(-1, 0)).w + wp_input.w);
        w.z = sample_cubic(float2(at) - scale * float2(wp_input.z, vy), 2u);
        let vx = 0.25 * (read_water(at + int2(1, 0)).z + read_water(at + int2(1, -1)).z
                       + read_water(at + int2(0, -1)).z + wp_input.z);
        w.w = sample_cubic(float2(at) - scale * float2(vx, wp_input.w), 3u);
        let velocity = 0.5 * (float2(read_water(at + int2(1, 0)).z,
                                       read_water(at + int2(0, 1)).w) + wp_input.zw);
        
        
        if ((params.dimensions.w & 2u) == 0u) {
            w.y = sample_cubic(float2(at) - scale * velocity, 1u);
        }
    }
    w.x = geo.x + w.y;
    if (abs(geo.x - previous_bottom_at(index(at))) > params.stepping.x && w.y > 1e-5) {
        w = float4(geo.x, 0.0, 0.0, 0.0);
    }
    write_water(at, w);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void extrapolate_height(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    var w = read_water(at);
    let geo = read_geometry(at);
    if ((boundary.flags.z & 2u) != 0u && geo.y >= 1.0 - 1e-5) {
        write_water(at, float4(geo.x, 0.0, 0.0, 0.0));
        return;
    }
    if (geo.y > 1.0 - 1e-5) {
        var distance = 65500.0;
        let radius = int(params.dimensions.z);
        for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {
            let position = at + int2(x, y);
            let n = read_water(position);
            let d = length(float2(float(x), float(y)));
            if (d < distance && read_geometry(position).y < 1.0 - 1e-5 && n.y > 1e-5) {
                w.x = n.x;
                distance = d;
            }
        }}
        w.y = w.x - geo.x;
    }
    write_water(at, w);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void update_velocity(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    let geo = read_geometry(at);
    let left = read_water(at + int2(-1, 0));
    let down = read_water(at + int2(0, -1));
    let left_geo = read_geometry(at + int2(-1, 0));
    let down_geo = read_geometry(at + int2(0, -1));
    let eps = 1e-8;
    var masks = float2(left_geo.y, down_geo.y);
    var collision = float2(left_geo.z, down_geo.w);
    if ((left_geo.x > wp_input.x && left.y < eps)
        || (geo.x > left.x && wp_input.y < eps) || (left.y < eps && wp_input.y < eps)) {
        collision.x = 0.0;
        masks.x = 1.0;
    }
    if ((down_geo.x > wp_input.x && down.y < eps)
        || (geo.x > down.x && wp_input.y < eps) || (down.y < eps && wp_input.y < eps)) {
        collision.y = 0.0;
        masks.y = 1.0;
    }
    let dt = params.stepping.y;
    let scale = dt_over_dx() * params.stepping.z;
    var velocity = wp_input.zw - scale * (wp_input.xx - float2(left.x, down.x));
    velocity = lerp(velocity, collision, masks);
    velocity = lerp(velocity, geo.zw, float2(geo.y));
    var speed = length(velocity);
    if (speed > eps) {
        let depth = select(velocity >= float2(0.0), float2(left.y, down.y), wp_input.yy);
        
        
        
        
        
        let resistance = dt * params.limits.x * speed
            / max(float2(eps), pow(depth / 100.0, float2(4.0 / 3.0)));
        velocity /= float2(1.0) + resistance;
    }
    velocity *= params.limits.y;
    speed = length(velocity);
    if (speed > eps) {
        velocity = clamp(speed, 0.0, params.stepping.w) * velocity / speed;
    }
    write_water(at, float4(wp_input.xy, velocity));
}

float limited_slope(float left, float right) {
    return sign(left) * max(0.0, min(abs(left), sign(left) * right));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void update_depth(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    let geo = read_geometry(at);
    if ((boundary.flags.z & 2u) != 0u && geo.y >= 1.0 - 1e-5) {
        write_water(at, float4(geo.x, 0.0, 0.0, 0.0));
        return;
    }
    let d = wp_input.y;
    let left = read_water(at + int2(-1, 0)).y;
    let right = read_water(at + int2(1, 0)).y;
    let down = read_water(at + int2(0, -1)).y;
    let up = read_water(at + int2(0, 1)).y;
    let left2 = read_water(at + int2(-2, 0)).y;
    let right2 = read_water(at + int2(2, 0)).y;
    let down2 = read_water(at + int2(0, -2)).y;
    let up2 = read_water(at + int2(0, 2)).y;
    let vx = wp_input.z;
    let vy = wp_input.w;
    let vr = read_water(at + int2(1, 0)).z;
    let vu = read_water(at + int2(0, 1)).w;
    var il: float = (float)0;
    var ir: float = (float)0;
    var ib: float = (float)0;
    var iu: float = (float)0;
    if (vr > 0.0) { ir = d + 0.5 * limited_slope(d - left, right - d); }
    else { ir = right - 0.5 * limited_slope(right - d, right2 - right); }
    if (vx > 0.0) { il = left + 0.5 * limited_slope(left - left2, d - left); }
    else { il = d - 0.5 * limited_slope(d - left, right - d); }
    if (vu > 0.0) { iu = d + 0.5 * limited_slope(d - down, up - d); }
    else { iu = up - 0.5 * limited_slope(up - d, up2 - up); }
    if (vy > 0.0) { ib = down + 0.5 * limited_slope(down - down2, d - down); }
    else { ib = d - 0.5 * limited_slope(d - down, up - d); }
    
    
    
    var wet: float = 0.0;
    wet += float(select(left > 1e-8, 1, 0));
    wet += float(select(right > 1e-8, 1, 0));
    wet += float(select(down > 1e-8, 1, 0));
    wet += float(select(up > 1e-8, 1, 0));
    
    let divisor = select((boundary.flags.z & 2u) != 0u, max(wet, 1.0), wet);
    let average = (left + right + down + up) / divisor;
    let adjustment = max(0.0, average - params.limits.w * params.stepping.x
        / (params.stepping.z * params.stepping.y));
    il -= adjustment;
    ir -= adjustment;
    ib -= adjustment;
    iu -= adjustment;
    var depth = d - dt_over_dx()
        * ((ir * vr - il * vx) + (iu * vu - ib * vy));
    depth -= params.stepping.y * params.fade.y
        * (1.0 - smoothstep(0.0, params.stepping.x * params.fade.x, depth));
    depth = min(max(lerp(depth, d, geo.y), 0.0), params.limits.z);
    write_water(at, float4(geo.x + depth, depth, wp_input.zw));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void match_spline(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    var water = wp_input;
    if (boundary.flags.y != 0u) {
        let info = water_info_at(index(at));
        let bottom = read_geometry(at).x;
        water.y = max(wp_input.y - params.stepping.y * boundary.times.w
            * (1.0 - smoothstep(0.0, 0.1, info.y)), 0.0);
        water.x = bottom + wp_input.y;
        if (water.x < info.x && water.y > 1e-5 && info.y > 1e-5) {
            water.x = min(water.x + boundary.times.z, info.x);
            water.y = water.x - bottom;
        }
    }
    write_water(at, water);
}



float surface_neighbour_weight(float distance, int radius, int method, bool extrap, float n_height, float input_height) {
    var weight = 0.0;
    if (extrap) { weight = distance; }
    else if (method != 0) {
        weight = 1.0 - smoothstep(0.0, float(radius), distance);
        if (method == 1) { weight *= 1.0 - smoothstep(0.0, presentation.smoothing.y, abs(n_height - input_height)); }
        else if (method == 2) { weight *= smoothstep(0.0, presentation.smoothing.y, abs(n_height - input_height)); }
    }
    return weight;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void prepare_surface(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    let border = int(presentation.smoothing.w);
    let maximum = int2(params.dimensions.xy) - 1;
    let is_border = any(at < int2(border)) || any(at > maximum - border);
    let extrap = !is_border && (read_geometry(at).y > 1.0 - 1e-5 || wp_input.y < 1e-5);
    var height = select(extrap, 0.0, wp_input.x);
    var depth = select(extrap, 0.0, wp_input.y);
    var weight_height = select(extrap, 0.0, 1.0);
    var weight_depth = weight_height;
    let radius = int(presentation.smoothing.x);
    let depth_radius = max(radius - 2, 1);
    let method = select(presentation.smoothing.y < 1e-8, 3, int(presentation.smoothing.z));
    for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {
        
        if (x != 0 && y != 0) {
            let position = clamp_cell(at + int2(x, y));
            let n = read_water(position);
            if (read_geometry(position).y < 1.0 - 1e-5 && n.y > 1e-5) {
                let distance = length(float2(position - at));
                let weight = surface_neighbour_weight(distance, radius, method, extrap, n.x, wp_input.x);
                height += n.x * weight;
                weight_height += weight;
                if (abs(x) <= depth_radius && abs(y) <= depth_radius) {
                    depth += n.y * weight;
                    weight_depth += weight;
                }
            }
        }
    }}
    if (weight_height > 1e-8) { height /= weight_height; }
    else if (extrap) { height = wp_input.x; }
    if (weight_depth > 1e-8) { depth /= weight_depth; }
    else if (extrap) { depth = wp_input.y; }
    if (is_border || ((boundary.flags.z & 2u) != 0u && read_geometry(at).y >= 1.0 - 1e-5)) { depth = 0.0; }
    
    
    if (presentation.extension.x > 0.5 && !extrap) {
        height = max(height, read_geometry(at).x);
    }
    var velocity = float2(0.0);
    var weight = 0.0;
    
    for (var x = -1; x <= 1; x++) { for (var y = -1; y <= 1; y++) {
        let kernel = length(float2(1.0) - abs(float2(float(x), float(y))) / 2.0);
        velocity += read_water(clamp_cell(at + int2(x, y))).zw * kernel;
        weight += kernel;
    }}
    velocity /= weight;
    write_water(at, float4(height, wp_input.yzw));
    output_surface[index(at)] = float4(height, depth, velocity);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void compute_normals_and_reset(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    let dx = params.stepping.x;
    var normal = float3(0.0, 0.0, 1.0);
    if (wp_input.y > 1e-5) {
        let right = float3(dx, 0.0, read_water(at + int2(1, 0)).x - wp_input.x);
        let up = float3(0.0, dx, read_water(at + int2(0, 1)).x - wp_input.x);
        let product = cross(right, up);
        let magnitude = length(product);
        if (magnitude >= 1e-5) { normal = product / magnitude; }
    }
    store_normal(index(at), normal);
    write_water(at, float4(read_geometry(at).x + wp_input.y, wp_input.yzw));
}





[[vk::binding(6, 0)]] RWStructuredBuffer<uint> output_normals : register(u6, space0);

float previous_bottom_at(uint i) { return select(tiles.counts.y != 0u, 0.0, geometry[i].x); }
void store_previous_bottom(uint i, float bottom) {}
float4 water_info_at(uint i) { return float4(0.0); }
void store_normal(uint i, float3 normal) { output_normals[i] = river_pack_normal(normal); }





uint river_pack_normal(float3 n) {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if (n.z < 0.0) {
        p = (float2(1.0) - abs(p.yx)) * select(p >= float2(0.0), float2(1.0), float2(-1.0));
    }
    return wp_pack_snorm(p);
}
float3 river_unpack_normal(uint packed) {
    if (packed == 0u) { return float3(0.0, 0.0, 1.0); }
    let e = wp_unpack_snorm(packed);
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(n.x >= 0.0, -t, t);
    n.y += select(n.y >= 0.0, -t, t);
    return normalize(n);
}








struct Tiles {
    uint4 table;
    uint4 counts;
};[[vk::binding(1, 0)]] StructuredBuffer<float4> water : register(t1, space0); 
[[vk::binding(3, 0)]] RWStructuredBuffer<float4> output_water : register(u3, space0);
[[vk::binding(12, 0)]] ConstantBuffer<Tiles> tiles : register(b12, space0);
[[vk::binding(13, 0)]] StructuredBuffer<int> tile_slots : register(t13, space0); 
[[vk::binding(14, 0)]] StructuredBuffer<int2> slot_tiles : register(t14, space0);
[[vk::binding(15, 0)]] RWStructuredBuffer<Atomic<uint>> occupancy : register(u15, space0);


bool in_bounds(int2 at) {
    return all(at >= int2(0)) && all(at < int2(params.dimensions.xy));
}

int slot_of(int2 at) {
    let tile = uint2(at) >> uint2(tiles.table.w);
    return tile_slots[tile.y * tiles.table.x + tile.x];
}
uint local_index(int2 at) {
    let lane = uint2(at) & uint2(tiles.table.z - 1u);
    return lane.y * tiles.table.z + lane.x;
}
uint slot_index(int slot, int2 at) {
    return uint(slot) * tiles.table.z * tiles.table.z + local_index(at);
}

uint index(int2 at) { return slot_index(slot_of(at), at); }
float4 read_water(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    let slot = slot_of(at);
    if (slot < 0) { return float4(0.0); }
    return water[slot_index(slot, at)];
}
void write_water(int2 at, float4 value) {
    output_water[index(at)] = value;
}


float4 read_geometry(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    let slot = slot_of(at);
    if (slot < 0) { return float4(0.0, 1.0, 0.0, 0.0); }
    return geometry[slot_index(slot, at)];
}

int2 clamp_cell(int2 at) {
    return clamp(at, int2(0), int2(params.dimensions.xy) - 1);
}




float bilinear(float2 unit, uint channel) {
    let size = float2(params.dimensions.xy);
    let at = clamp(unit * size - 0.5, float2(0.0), size - 1.0);
    let cell = int2(floor(at));
    let f = at - float2(cell);
    let upper = clamp_cell(cell + int2(1));
    let a = read_water(cell)[channel];
    let b = read_water(int2(upper.x, cell.y))[channel];
    let c = read_water(int2(cell.x, upper.y))[channel];
    let d = read_water(upper)[channel];
    let bottom = a + f.x * (b - a);
    let top = c + f.x * (d - c);
    return bottom + f.y * (top - bottom);
}






int2 invocation_cell(uint3 id) {
    let slot = min(id.z, max(tiles.counts.x, 1u) - 1u);
    return slot_tiles[slot] * int(tiles.table.z) + int2(id.xy);
}
bool invocation_active(uint3 id, int2 at) {
    return id.z < tiles.counts.x && all(id.xy < uint2(tiles.table.z)) && in_bounds(at);
}



groupshared Atomic<uint> group_occupied;
[shader("compute")]
[numthreads(8, 8, 1)]
void tile_occupancy(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { (group_occupied).store(0u); }
    GroupMemoryBarrierWithGroupSync();
    let at = invocation_cell(id);
    if (invocation_active(id, at)) {
        let i = index(at);
        if (any(water[i] != float4(geometry[i].x, 0.0, 0.0, 0.0))) {
            (group_occupied).or(1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u && (group_occupied).load() != 0u && id.z < tiles.counts.x) {
        (occupancy[id.z]).or(1u);
    }
}












static const int SURFACE_LDS_RADIUS = 5;
static const int SURFACE_LDS_SIDE = 18; 



groupshared float2 surface_hd[324];

groupshared float2 surface_velocity[100];

float2 surface_masked(int2 c) {
    let n = read_water(c);
    return float2(n.x, select(read_geometry(c).y < 1.0 - 1e-5, n.y, 0.0));
}

float2 surface_neighbour(int2 origin, int2 p) {
    let u = p - origin + int2(SURFACE_LDS_RADIUS);
    if (all(u >= int2(0)) && all(u < int2(SURFACE_LDS_SIDE))) {
        return surface_hd[u.y * SURFACE_LDS_SIDE + u.x];
    }
    return surface_masked(clamp_cell(p));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void prepare_surface_shared(uint3 id : SV_DispatchThreadID, uint3 local : SV_GroupThreadID, uint lane : SV_GroupIndex) {
    let at = invocation_cell(id);
    let origin = at - int2(local.xy);
    for (var k = int(lane); k < SURFACE_LDS_SIDE * SURFACE_LDS_SIDE; k += 64) {
        let p = origin - int2(SURFACE_LDS_RADIUS) + int2(k % SURFACE_LDS_SIDE, k / SURFACE_LDS_SIDE);
        surface_hd[k] = surface_masked(clamp_cell(p));
    }
    for (var k = int(lane); k < 100; k += 64) {
        let p = origin - int2(1) + int2(k % 10, k / 10);
        surface_velocity[k] = read_water(clamp_cell(p)).zw;
    }
    GroupMemoryBarrierWithGroupSync();
    if (!invocation_active(id, at)) { return; }
    let wp_input = read_water(at);
    let border = int(presentation.smoothing.w);
    let maximum = int2(params.dimensions.xy) - 1;
    let is_border = any(at < int2(border)) || any(at > maximum - border);
    let extrap = !is_border && (read_geometry(at).y > 1.0 - 1e-5 || wp_input.y < 1e-5);
    var height = select(extrap, 0.0, wp_input.x);
    var depth = select(extrap, 0.0, wp_input.y);
    var weight_height = select(extrap, 0.0, 1.0);
    var weight_depth = weight_height;
    let radius = int(presentation.smoothing.x);
    let depth_radius = max(radius - 2, 1);
    let method = select(presentation.smoothing.y < 1e-8, 3, int(presentation.smoothing.z));
    for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {
        
        if (x != 0 && y != 0) {
            let position = clamp_cell(at + int2(x, y));
            let n = surface_neighbour(origin, at + int2(x, y));
            if (n.y > 1e-5) {
                let distance = length(float2(position - at));
                let weight = surface_neighbour_weight(distance, radius, method, extrap, n.x, wp_input.x);
                height += n.x * weight;
                weight_height += weight;
                if (abs(x) <= depth_radius && abs(y) <= depth_radius) {
                    depth += n.y * weight;
                    weight_depth += weight;
                }
            }
        }
    }}
    if (weight_height > 1e-8) { height /= weight_height; }
    else if (extrap) { height = wp_input.x; }
    if (weight_depth > 1e-8) { depth /= weight_depth; }
    else if (extrap) { depth = wp_input.y; }
    if (is_border) { depth = 0.0; }
    if (presentation.extension.x > 0.5 && !extrap) {
        height = max(height, read_geometry(at).x);
    }
    var velocity = float2(0.0);
    var weight = 0.0;
    let ring = int2(local.xy) + int2(1);
    for (var x = -1; x <= 1; x++) { for (var y = -1; y <= 1; y++) {
        let kernel = length(float2(1.0) - abs(float2(float(x), float(y))) / 2.0);
        velocity += surface_velocity[(ring.y + y) * 10 + ring.x + x] * kernel;
        weight += kernel;
    }}
    velocity /= weight;
    write_water(at, float4(height, wp_input.yzw));
    output_surface[index(at)] = float4(height, depth, velocity);
}



