// Port of UE 5.8.1 WaterAdvanced Grid2D_SW_River cached shader stages 6..14.
// Original algorithms: Copyright Epic Games, Inc. All Rights Reserved.
// See scripts/ue-water-inspect.py and the river provenance document.
// This file supplies individual stages, not a complete hydraulic solver.
// Water/velocity attributes use the source's Float override: R32f array layers.
// Geometry/output format parity remains separate.
// Cell storage and addressing come from a prelude appended at build time:
// shallow_dense.wgsl (the native single rectangle) or shallow_sparse.wgsl
// (resident tiles of a virtual rectangle; not an Unreal system). Both keep
// the dense coordinates and edge policy, so these stage bodies are shared.
// PreSim bottom history (binding 4), normals (6) and WaterInfo (8) are
// reached through a storage prelude: shallow_storage_full.wgsl holds the
// native buffers; the sparse r_riverStorageMode 1/2 preludes derive them.

struct Parameters {
    uint4 dimensions;
    float4 stepping;
    float4 limits;
    float4 fade;
};

[[vk::binding(0, 0)]] ConstantBuffer<Parameters> params : register(b0, space0);

[[vk::binding(2, 0)]] StructuredBuffer<float4> geometry : register(t2, space0);

uint djk_length_geometry() { uint n, stride; geometry.GetDimensions(n,stride); return n; }

struct RenderControls {
    float4 smoothing;
    float4 extension;
};

[[vk::binding(5, 0)]] ConstantBuffer<RenderControls> presentation : register(b5, space0);

[[vk::binding(7, 0)]] RWStructuredBuffer<float4> output_surface : register(u7, space0);

uint djk_length_output_surface() { uint n, stride; output_surface.GetDimensions(n,stride); return n; }

// size_sink.w: 0 source, 1 sink (Unreal); 2 developer drain (not Unreal):
// position xy centre, z level, size x radius, y max removal (cm/frame, 0 unlimited).
struct SourceBox {
    float4 position_angle;
    float4 size_sink;
};

struct Boundary {
    float4 times;
    float4 origin;
    uint4 flags;
};

[[vk::binding(9, 0)]] StructuredBuffer<SourceBox> source_boxes : register(t9, space0);

uint djk_length_source_boxes() { uint n, stride; source_boxes.GetDimensions(n,stride); return n; }

[[vk::binding(10, 0)]] ConstantBuffer<Boundary> boundary : register(b10, space0);

float dt_over_dx() {
    return 1.0 / (params.stepping.x / params.stepping.y);
}

// PreSim's PrevBottomContour = BottomContour. For fixed captured geometry,
// only the first step uses the reset zero; later cycles snapshot this bottom.
[shader("compute")]
[numthreads(8, 8, 1)]
void snapshot_bottom(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let i = index(at);
    store_previous_bottom(i, geometry[i].x);
}

// NiagaraDataInterfaceGrid2DCollection.ush::Basic1DCubic, not Catmull-Rom.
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
            // info.y is the resting depth. times.y (r_riverPromotionFlow) scales how far
            // a source lifts and a drain lowers it, and how fast.
            let target_depth = clamp(info.y + (info.x - geo.x - info.y) * boundary.times.y, 0.0, params.limits.z);
            // origin.w: how much of their rate the sources pour (river_solve.rs, `Inflow`).
            let limit = abs(info.z) * boundary.times.x * boundary.times.y * djk_select(1.0, boundary.origin.w, info.z > 0.0);
            let delta = djk_select(-min(max(depth - target_depth, 0.0), limit), min(max(target_depth - depth, 0.0), limit), info.z > 0.0);
            water.y = max(depth + delta, 0.0);
            water.x = geo.x + water.y;
        }
        // r_riverMovers: a brush that fills info.w of this column and moves at geo.zw (river_movers.slang) drags
        // the water along, harder the faster it passes: quadratic drag over about a metre, a blade's width.
        if (info.w > 0.0 && geo.y < 1.0 - 1e-5 && water.y > 1e-5) {
            let pull = info.w * length(geo.zw - water.zw) / 100.0 * boundary.times.x;
            water.zw = lerp(water.zw, geo.zw, float2(pull / (1.0 + pull)));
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
                    let target_height = djk_select(geo.x, info.x, info.y > 1e-5);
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
    let input = read_water(at);


    let depth = min(max(input.y, 0.0), params.limits.z);
    write_water(at, float4(read_geometry(at).x + depth, depth, input.zw));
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
    let input = read_water(at);
    let geo = read_geometry(at);
    var w = input;
    if (geo.y < 1.0 - 1e-5 && input.y > params.fade.w) {
        let scale = dt_over_dx() * params.fade.z;
        let vy = 0.25 * (read_water(at + int2(0, 1)).w + read_water(at + int2(-1, 1)).w
        + read_water(at + int2(-1, 0)).w + input.w);
        w.z = sample_cubic(float2(at) - scale * float2(input.z, vy), 2u);
        let vx = 0.25 * (read_water(at + int2(1, 0)).z + read_water(at + int2(1, -1)).z
        + read_water(at + int2(0, -1)).z + input.z);
        w.w = sample_cubic(float2(at) - scale * float2(vx, input.w), 3u);
        let velocity = 0.5 * (float2(read_water(at + int2(1, 0)).z,
        read_water(at + int2(0, 1)).w) + input.zw);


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
    let input = read_water(at);
    let geo = read_geometry(at);
    let left = read_water(at + int2(-1, 0));
    let down = read_water(at + int2(0, -1));
    let left_geo = read_geometry(at + int2(-1, 0));
    let down_geo = read_geometry(at + int2(0, -1));
    let eps = 1e-8;
    var masks = float2(left_geo.y, down_geo.y);
    var collision = float2(left_geo.z, down_geo.w);
    if ((left_geo.x > input.x && left.y < eps)
    || (geo.x > left.x && input.y < eps) || (left.y < eps && input.y < eps)) {
        collision.x = 0.0;
        masks.x = 1.0;
    }
    if ((down_geo.x > input.x && down.y < eps)
    || (geo.x > down.x && input.y < eps) || (down.y < eps && input.y < eps)) {
        collision.y = 0.0;
        masks.y = 1.0;
    }
    let dt = params.stepping.y;
    let scale = dt_over_dx() * params.stepping.z;
    var velocity = input.zw - scale * (input.xx - float2(left.x, down.x));
    velocity = lerp(velocity, collision, masks);
    velocity = lerp(velocity, geo.zw, float2(geo.y));
    var speed = length(velocity);
    if (speed > eps) {
        let depth = djk_select(input.yy, float2(left.y, down.y), velocity >= float2(0.0));





        let resistance = dt * params.limits.x * speed
        / max(float2(eps), pow(depth / 100.0, float2(4.0 / 3.0)));
        velocity /= float2(1.0) + resistance;
    }
    velocity *= params.limits.y;
    speed = length(velocity);
    if (speed > eps) {
        velocity = clamp(speed, 0.0, params.stepping.w) * velocity / speed;
    }
    write_water(at, float4(input.xy, velocity));
}

float limited_slope(float left, float right) {
    return sign(left) * max(0.0, min(abs(left), sign(left) * right));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void update_depth(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let input = read_water(at);
    let geo = read_geometry(at);
    if ((boundary.flags.z & 2u) != 0u && geo.y >= 1.0 - 1e-5) {
        write_water(at, float4(geo.x, 0.0, 0.0, 0.0));
        return;
    }
    let d = input.y;
    let left = read_water(at + int2(-1, 0)).y;
    let right = read_water(at + int2(1, 0)).y;
    let down = read_water(at + int2(0, -1)).y;
    let up = read_water(at + int2(0, 1)).y;
    let left2 = read_water(at + int2(-2, 0)).y;
    let right2 = read_water(at + int2(2, 0)).y;
    let down2 = read_water(at + int2(0, -2)).y;
    let up2 = read_water(at + int2(0, 2)).y;
    let vx = input.z;
    let vy = input.w;
    let vr = read_water(at + int2(1, 0)).z;
    let vu = read_water(at + int2(0, 1)).w;
    float il = (float)0;
    float ir = (float)0;
    float ib = (float)0;
    float iu = (float)0;
    if (vr > 0.0) { ir = d + 0.5 * limited_slope(d - left, right - d); }
    else { ir = right - 0.5 * limited_slope(right - d, right2 - right); }
    if (vx > 0.0) { il = left + 0.5 * limited_slope(left - left2, d - left); }
    else { il = d - 0.5 * limited_slope(d - left, right - d); }
    if (vu > 0.0) { iu = d + 0.5 * limited_slope(d - down, up - d); }
    else { iu = up - 0.5 * limited_slope(up - d, up2 - up); }
    if (vy > 0.0) { ib = down + 0.5 * limited_slope(down - down2, d - down); }
    else { ib = d - 0.5 * limited_slope(d - down, up - d); }



    float wet = 0.0;
    wet += float(djk_select(0, 1, left > 1e-8));
    wet += float(djk_select(0, 1, right > 1e-8));
    wet += float(djk_select(0, 1, down > 1e-8));
    wet += float(djk_select(0, 1, up > 1e-8));

    let divisor = djk_select(wet, max(wet, 1.0), (boundary.flags.z & 2u) != 0u);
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
    write_water(at, float4(geo.x + depth, depth, input.zw));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void match_spline(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let input = read_water(at);
    var water = input;
    if (boundary.flags.y != 0u) {
        let info = water_info_at(index(at));
        let bottom = read_geometry(at).x;
        water.y = max(input.y - params.stepping.y * boundary.times.w
        * (1.0 - smoothstep(0.0, 0.1, info.y)), 0.0);
        water.x = bottom + input.y;
        if (water.x < info.x && water.y > 1e-5 && info.y > 1e-5) {
            water.x = min(water.x + boundary.times.z, info.x);
            water.y = water.x - bottom;
        }
    }
    write_water(at, water);
}

// Shared distance weighting for global and workgroup-staged neighbours.
// Keep the caller's collider, residency, and border policy separate.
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
    let input = read_water(at);
    let border = int(presentation.smoothing.w);
    let maximum = int2(params.dimensions.xy) - 1;
    let is_border = any(at < int2(border)) || any(at > maximum - border);
    let extrap = !is_border && (read_geometry(at).y > 1.0 - 1e-5 || input.y < 1e-5);
    var height = djk_select(input.x, 0.0, extrap);
    var depth = djk_select(input.y, 0.0, extrap);
    var weight_height = djk_select(1.0, 0.0, extrap);
    var weight_depth = weight_height;
    let radius = int(presentation.smoothing.x);
    let depth_radius = max(radius - 2, 1);
    let method = djk_select(int(presentation.smoothing.z), 3, presentation.smoothing.y < 1e-8);
    for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {

            if (x != 0 && y != 0) {
                let position = clamp_cell(at + int2(x, y));
                let n = read_water(position);
                if (read_geometry(position).y < 1.0 - 1e-5 && n.y > 1e-5) {
                    let distance = length(float2(position - at));
                    let weight = surface_neighbour_weight(distance, radius, method, extrap, n.x, input.x);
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
    else if (extrap) { height = input.x; }
    if (weight_depth > 1e-8) { depth /= weight_depth; }
    else if (extrap) { depth = input.y; }
    if (is_border) { depth = 0.0; }
    else if ((boundary.flags.z & 2u) != 0u && read_geometry(at).y >= 1.0 - 1e-5) {
        // A promoted river is drawn on into the rock it touches (info.y > 0 there),
        // but not past its open ends.
        let covered = water_info_at(index(at)).y;
        depth = djk_select(0.0, max(depth, 0.01 * covered), covered > 0.0);
    }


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
    write_water(at, float4(height, input.yzw));
    output_surface[index(at)] = float4(height, depth, velocity);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void compute_normals_and_reset(uint3 id : SV_DispatchThreadID) {
    let at = invocation_cell(id);
    if (!invocation_active(id, at)) { return; }
    let input = read_water(at);
    let dx = params.stepping.x;
    var normal = float3(0.0, 0.0, 1.0);
    if (input.y > 1e-5) {
        let right = float3(dx, 0.0, read_water(at + int2(1, 0)).x - input.x);
        let up = float3(0.0, dx, read_water(at + int2(0, 1)).x - input.x);
        let product = cross(right, up);
        let magnitude = length(product);
        if (magnitude >= 1e-5) { normal = product / magnitude; }
    }
    store_normal(index(at), normal);
    write_water(at, float4(read_geometry(at).x + input.y, input.yzw));
}
