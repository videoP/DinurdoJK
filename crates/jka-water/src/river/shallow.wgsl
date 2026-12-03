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
    dimensions: vec4<u32>, // nx, ny, extrapolation radius, flags: 1 extrapolate into dry, 2 no depth advection (not Unreal)
    stepping: vec4<f32>,   // dx (cm), dt (s), gravity (cm/s2), max velocity (cm/s)
    limits: vec4<f32>,     // Manning friction, velocity dissipation, max depth, integration depth max
    fade: vec4<f32>,       // shallow fade start/speed, advection multiplier, minimum advected depth
}
@group(0) @binding(0) var<uniform> params: Parameters;
@group(0) @binding(2) var<storage, read> geometry: array<vec4<f32>>; // bottom, collider, collision vx/vy
struct RenderControls {
    smoothing: vec4<f32>, // native: radius, height cutoff, method, border
    // Not Unreal: x > 0.5 keeps a wet cell's render height at or above its
    // own bed (pourovers otherwise ramp under the lip); yzw unused.
    extension: vec4<f32>,
}
@group(0) @binding(5) var<uniform> presentation: RenderControls;
@group(0) @binding(7) var<storage, read_write> output_surface: array<vec4<f32>>;

// size_sink.w: 0 source, 1 sink (Unreal); 2 developer drain (not Unreal):
// position xy centre, z level, size x radius, y max removal (cm/frame, 0 unlimited).
struct SourceBox { position_angle: vec4<f32>, size_sink: vec4<f32> }
struct Boundary {
    times: vec4<f32>,  // Engine.DeltaTime, sink rate, height-match amount, outside removal rate
    origin: vec4<f32>, // xyz first grid corner; w: optional CFS max source-cell rise per solver frame (cm)
    flags: vec4<u32>,  // box count, match spline, 1: source boxes disabled (not Unreal), unused
}
@group(0) @binding(9) var<storage, read> source_boxes: array<SourceBox>;
@group(0) @binding(10) var<uniform> boundary: Boundary;

fn dt_over_dx() -> f32 { return 1.0 / (params.stepping.x / params.stepping.y); }

// PreSim's PrevBottomContour = BottomContour. For fixed captured geometry,
// only the first step uses the reset zero; later cycles snapshot this bottom.
@compute @workgroup_size(8,8)
fn snapshot_bottom(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let i = index(at);
    store_previous_bottom(i, geometry[i].x);
}

// NiagaraDataInterfaceGrid2DCollection.ush::Basic1DCubic, not Catmull-Rom.
fn basic_cubic(v: vec4<f32>, t: f32) -> f32 {
    if abs(v.z - v.y) < 1.1754943508e-38 { return v.y; }
    let a1 = -1.0 / 3.0 * v.x - 0.5 * v.y + v.z - 1.0 / 6.0 * v.w;
    let a2 = 0.5 * v.x - v.y + 0.5 * v.z;
    let a3 = -1.0 / 6.0 * v.x + 0.5 * v.y - 0.5 * v.z + 1.0 / 6.0 * v.w;
    return a3 * t * t * t + a2 * t * t + a1 * t + v.y;
}

fn sample_cubic(sample_index: vec2<f32>, channel: u32) -> f32 {
    // Keep Niagara's IndexToUnit -> Basic2DCubic GridPos round trip. Its f32
    // rounding matters near integer cell boundaries; do not cancel it.
    let dimensions = vec2<f32>(params.dimensions.xy);
    let unit = (sample_index + 0.5) * (vec2<f32>(1.0) / dimensions);
    let at = unit * dimensions - 0.5;
    let cell = vec2<i32>(floor(at));
    if any(cell < vec2<i32>(2)) || any(cell >= vec2<i32>(params.dimensions.xy) - 3) {
        return bilinear(unit, channel);
    }
    let t = fract(at);
    var rows = vec4<f32>(0.0);
    var minimum = 3.402823466e+38;
    var maximum = -3.402823466e+38;
    for (var j = 0; j < 4; j++) {
        var values = vec4<f32>(0.0);
        for (var i = 0; i < 4; i++) {
            let value = read_water(cell + vec2<i32>(i - 1, j - 1))[channel];
            values[u32(i)] = value;
            minimum = min(value, minimum);
            maximum = max(value, maximum);
        }
        rows[u32(j)] = basic_cubic(values, t.x);
    }
    let value = basic_cubic(rows, t.y);
    if value < minimum || value > maximum { return bilinear(unit, channel); }
    return value;
}

@compute @workgroup_size(8, 8)
fn source_and_sink(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    var water = read_water(at);
    let geo = read_geometry(at);
    if (boundary.flags.z & 2u) != 0u {
        // Promoted river only: finite, one-directional exchanges at reconstructed
        // terminal cells; interior flow remains the native conservative solver.
        let info = water_info_at(index(at));
        if geo.y >= 1.0 - 1e-5 {
            water = vec4<f32>(geo.x, 0.0, 0.0, 0.0);
        } else if info.z != 0.0 {
            let depth = max(water.y, 0.0);
            let target_depth = clamp(info.x - geo.x, 0.0, params.limits.z);
            let limit = abs(info.z) * boundary.times.x;
            let delta = select(-min(max(depth - target_depth, 0.0), limit), min(max(target_depth - depth, 0.0), limit), info.z > 0.0);
            water.y = max(depth + delta, 0.0);
            water.x = geo.x + water.y;
        }
        write_water(at, water);
        return;
    }
    let position = boundary.origin.xyz + vec3<f32>((vec2<f32>(at) + 0.5) * params.stepping.x, 0.0);
    for (var sink = 0u; sink < 2u; sink++) {
        for (var i = 0u; i < boundary.flags.x; i++) {
            let box = source_boxes[i];
            if u32(box.size_sink.w) != sink { continue; }
            let local = position - box.position_angle.xyz;
            let axis = vec3<f32>(0.0, 0.0, sin(box.position_angle.w / 2.0));
            let rotation_w = -cos(box.position_angle.w / 2.0);
            let rotated = local + cross(axis, local) * 2.0 * rotation_w
                + cross(axis, cross(axis, local) * 2.0);
            if sink == 0u && (boundary.flags.z & 1u) == 0u && all(rotated >= -0.5 * box.size_sink.xyz) && all(rotated <= 0.5 * box.size_sink.xyz) {
                let source_height = box.position_angle.z + 0.5 * box.size_sink.z;
                if boundary.origin.w > 0.0 {
                    // Height+CFS: only add water up to the target level, at a
                    // bounded volume per solver frame. Never remove overflow.
                    let current_depth = max(water.y, 0.0);
                    let available = max(source_height - (geo.x + current_depth), 0.0);
                    water.y = current_depth + min(available, boundary.origin.w);
                    water.x = geo.x + water.y;
                } else {
                    // Existing native height mode: unlimited instantaneous fill.
                    water.x = source_height;
                    water.y = water.x - geo.x;
                }
                // Cached source velocity is zero and nonadditive: never replaces
                // an existing velocity under the source's magnitude comparison.
            }
            if sink != 0u && water.y > 1e-5 {
                let distance = abs(rotated.y);
                let radius = box.size_sink.x;
                if distance <= radius {
                    let info = water_info_at(index(at));
                    let target_height = select(geo.x, info.x, info.y > 1e-5);
                    let blend = smoothstep(0.0, radius, distance);
                    let goal = mix(target_height, water.x, blend);
                    water.x += boundary.times.y * (goal - water.x) * boundary.times.x;
                    water.y = water.x - geo.x;
                    water.z += 0.1 * boundary.times.y * (blend * water.z - water.z) * boundary.times.x;
                    water.w += 0.1 * boundary.times.y * (blend * water.w - water.w) * boundary.times.x;
                }
            }
        }
    }
    // Developer drains (boundary::drain): remove the water standing above the
    // drain level inside the circle, optionally capped per solver frame.
    if geo.y < 1.0 - 1e-5 {
        for (var i = 0u; i < boundary.flags.x; i++) {
            let box = source_boxes[i];
            if u32(box.size_sink.w) != 2u { continue; }
            let offset = position.xy - box.position_angle.xy;
            if dot(offset, offset) > box.size_sink.x * box.size_sink.x || water.y <= 1e-5 { continue; }
            var removal = water.x - max(box.position_angle.z, geo.x);
            if removal <= 0.0 { continue; }
            if box.size_sink.y > 0.0 { removal = min(removal, box.size_sink.y); }
            water.y = max(water.y - removal, 0.0);
            water.x = geo.x + water.y;
        }
    }
    write_water(at, water);
}

@compute @workgroup_size(8, 8)
fn distribute_overlap(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let input = read_water(at);
    // The selected cached shader passes half-width 0 and overlap multiplier 0.
    // Its remaining operation is depth clamping and height reconstruction.
    let depth = min(max(input.y, 0.0), params.limits.z);
    write_water(at, vec4<f32>(read_geometry(at).x + depth, depth, input.zw));
}

@compute @workgroup_size(8, 8)
fn extrapolate_velocity(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    var w = read_water(at);
    if (boundary.flags.z & 2u) != 0u && read_geometry(at).y >= 1.0 - 1e-5 {
        write_water(at, w);
        return;
    }
    if (w.y < 1e-5 && (params.dimensions.w & 1u) != 0u) || read_geometry(at).y > 1.0 - 1e-5 {
        var distance = 65500.0;
        let radius = i32(params.dimensions.z);
        for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {
            let n = read_water(at + vec2<i32>(x, y));
            let d = length(vec2<f32>(f32(x), f32(y)));
            // The source fetches neighbor collider data but does not filter on it.
            if d < distance && n.y > 1e-5 && n.x > w.x && length(n.zw) > 1e-5 {
                w.z = n.z;
                w.w = n.w;
                distance = d;
            }
        }}
    }
    write_water(at, w);
}

@compute @workgroup_size(8, 8)
fn advect_water(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let input = read_water(at);
    let geo = read_geometry(at);
    var w = input;
    if geo.y < 1.0 - 1e-5 && input.y > params.fade.w {
        let scale = dt_over_dx() * params.fade.z;
        let vy = 0.25 * (read_water(at + vec2<i32>(0, 1)).w + read_water(at + vec2<i32>(-1, 1)).w
                       + read_water(at + vec2<i32>(-1, 0)).w + input.w);
        w.z = sample_cubic(vec2<f32>(at) - scale * vec2<f32>(input.z, vy), 2u);
        let vx = 0.25 * (read_water(at + vec2<i32>(1, 0)).z + read_water(at + vec2<i32>(1, -1)).z
                       + read_water(at + vec2<i32>(0, -1)).z + input.z);
        w.w = sample_cubic(vec2<f32>(at) - scale * vec2<f32>(vx, input.w), 3u);
        let velocity = 0.5 * (vec2<f32>(read_water(at + vec2<i32>(1, 0)).z,
                                       read_water(at + vec2<i32>(0, 1)).w) + input.zw);
        // Flag 2 (Transport::advect_depth false): depth moves by the
        // conservative UpdateDepth fluxes only.
        if (params.dimensions.w & 2u) == 0u {
            w.y = sample_cubic(vec2<f32>(at) - scale * velocity, 1u);
        }
    }
    w.x = geo.x + w.y;
    if abs(geo.x - previous_bottom_at(index(at))) > params.stepping.x && w.y > 1e-5 {
        w = vec4<f32>(geo.x, 0.0, 0.0, 0.0);
    }
    write_water(at, w);
}

@compute @workgroup_size(8, 8)
fn extrapolate_height(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    var w = read_water(at);
    let geo = read_geometry(at);
    if (boundary.flags.z & 2u) != 0u && geo.y >= 1.0 - 1e-5 {
        write_water(at, vec4<f32>(geo.x, 0.0, 0.0, 0.0));
        return;
    }
    if geo.y > 1.0 - 1e-5 {
        var distance = 65500.0;
        let radius = i32(params.dimensions.z);
        for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {
            let position = at + vec2<i32>(x, y);
            let n = read_water(position);
            let d = length(vec2<f32>(f32(x), f32(y)));
            if d < distance && read_geometry(position).y < 1.0 - 1e-5 && n.y > 1e-5 {
                w.x = n.x;
                distance = d;
            }
        }}
        w.y = w.x - geo.x;
    }
    write_water(at, w);
}

@compute @workgroup_size(8, 8)
fn update_velocity(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let input = read_water(at);
    let geo = read_geometry(at);
    let left = read_water(at + vec2<i32>(-1, 0));
    let down = read_water(at + vec2<i32>(0, -1));
    let left_geo = read_geometry(at + vec2<i32>(-1, 0));
    let down_geo = read_geometry(at + vec2<i32>(0, -1));
    let eps = 1e-8;
    var masks = vec2<f32>(left_geo.y, down_geo.y);
    var collision = vec2<f32>(left_geo.z, down_geo.w);
    if (left_geo.x > input.x && left.y < eps)
        || (geo.x > left.x && input.y < eps) || (left.y < eps && input.y < eps) {
        collision.x = 0.0;
        masks.x = 1.0;
    }
    if (down_geo.x > input.x && down.y < eps)
        || (geo.x > down.x && input.y < eps) || (down.y < eps && input.y < eps) {
        collision.y = 0.0;
        masks.y = 1.0;
    }
    let dt = params.stepping.y;
    let scale = dt_over_dx() * params.stepping.z;
    var velocity = input.zw - scale * (input.xx - vec2<f32>(left.x, down.x));
    velocity = mix(velocity, collision, masks);
    velocity = mix(velocity, geo.zw, vec2<f32>(geo.y));
    var speed = length(velocity);
    if speed > eps {
        let depth = select(input.yy, vec2<f32>(left.y, down.y), velocity >= vec2<f32>(0.0));
        // Not Unreal: semi-implicit Manning friction, v / (1 + dt*n*|v|/R).
        // Unreal's explicit force clamped at |v|/dt cancels the whole face
        // velocity once dt*n*|v|/R >= 1, so a large pressure jump over a
        // steep lip yielded zero runoff for thin water (more drop, less flow).
        // Identical to first order wherever friction is weak (deep or slow flow).
        let resistance = dt * params.limits.x * speed
            / max(vec2<f32>(eps), pow(depth / 100.0, vec2<f32>(4.0 / 3.0)));
        velocity /= vec2<f32>(1.0) + resistance;
    }
    velocity *= params.limits.y;
    speed = length(velocity);
    if speed > eps {
        velocity = clamp(speed, 0.0, params.stepping.w) * velocity / speed;
    }
    write_water(at, vec4<f32>(input.xy, velocity));
}

fn limited_slope(left: f32, right: f32) -> f32 {
    return sign(left) * max(0.0, min(abs(left), sign(left) * right));
}

@compute @workgroup_size(8, 8)
fn update_depth(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let input = read_water(at);
    let geo = read_geometry(at);
    if (boundary.flags.z & 2u) != 0u && geo.y >= 1.0 - 1e-5 {
        write_water(at, vec4<f32>(geo.x, 0.0, 0.0, 0.0));
        return;
    }
    let d = input.y;
    let left = read_water(at + vec2<i32>(-1, 0)).y;
    let right = read_water(at + vec2<i32>(1, 0)).y;
    let down = read_water(at + vec2<i32>(0, -1)).y;
    let up = read_water(at + vec2<i32>(0, 1)).y;
    let left2 = read_water(at + vec2<i32>(-2, 0)).y;
    let right2 = read_water(at + vec2<i32>(2, 0)).y;
    let down2 = read_water(at + vec2<i32>(0, -2)).y;
    let up2 = read_water(at + vec2<i32>(0, 2)).y;
    let vx = input.z;
    let vy = input.w;
    let vr = read_water(at + vec2<i32>(1, 0)).z;
    let vu = read_water(at + vec2<i32>(0, 1)).w;
    var il: f32;
    var ir: f32;
    var ib: f32;
    var iu: f32;
    if vr > 0.0 { ir = d + 0.5 * limited_slope(d - left, right - d); }
    else { ir = right - 0.5 * limited_slope(right - d, right2 - right); }
    if vx > 0.0 { il = left + 0.5 * limited_slope(left - left2, d - left); }
    else { il = d - 0.5 * limited_slope(d - left, right - d); }
    if vu > 0.0 { iu = d + 0.5 * limited_slope(d - down, up - d); }
    else { iu = up - 0.5 * limited_slope(up - d, up2 - up); }
    if vy > 0.0 { ib = down + 0.5 * limited_slope(down - down2, d - down); }
    else { ib = d - 0.5 * limited_slope(d - down, up - d); }
    // Source TotalWeight accumulates four scalar integer ternaries into f32.
    // Keep that form: a vector dot/select rewrite emitted invalid dot4.f64
    // through the bundled DXC, although FXC and Vulkan accepted it.
    var wet: f32 = 0.0;
    wet += f32(select(0i, 1i, left > 1e-8));
    wet += f32(select(0i, 1i, right > 1e-8));
    wet += f32(select(0i, 1i, down > 1e-8));
    wet += f32(select(0i, 1i, up > 1e-8));
    // Preserve the source expression; all-dry behavior needs backend validation.
    let divisor = select(wet, max(wet, 1.0), (boundary.flags.z & 2u) != 0u);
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
    depth = min(max(mix(depth, d, geo.y), 0.0), params.limits.z);
    write_water(at, vec4<f32>(geo.x + depth, depth, input.zw));
}

@compute @workgroup_size(8, 8)
fn match_spline(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let input = read_water(at);
    var water = input;
    if boundary.flags.y != 0u {
        let info = water_info_at(index(at));
        let bottom = read_geometry(at).x;
        water.y = max(input.y - params.stepping.y * boundary.times.w
            * (1.0 - smoothstep(0.0, 0.1, info.y)), 0.0);
        water.x = bottom + input.y;
        if water.x < info.x && water.y > 1e-5 && info.y > 1e-5 {
            water.x = min(water.x + boundary.times.z, info.x);
            water.y = water.x - bottom;
        }
    }
    write_water(at, water);
}

// Shared distance weighting for global and workgroup-staged neighbours.
// Keep the caller's collider, residency, and border policy separate.
fn surface_neighbour_weight(distance: f32, radius: i32, method: i32, extrap: bool, n_height: f32, input_height: f32) -> f32 {
    var weight = 0.0;
    if extrap { weight = distance; }
    else if method != 0 {
        weight = 1.0 - smoothstep(0.0, f32(radius), distance);
        if method == 1 { weight *= 1.0 - smoothstep(0.0, presentation.smoothing.y, abs(n_height - input_height)); }
        else if method == 2 { weight *= smoothstep(0.0, presentation.smoothing.y, abs(n_height - input_height)); }
    }
    return weight;
}

@compute @workgroup_size(8, 8)
fn prepare_surface(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let input = read_water(at);
    let border = i32(presentation.smoothing.w);
    let maximum = vec2<i32>(params.dimensions.xy) - 1;
    let is_border = any(at < vec2<i32>(border)) || any(at > maximum - border);
    let extrap = !is_border && (read_geometry(at).y > 1.0 - 1e-5 || input.y < 1e-5);
    var height = select(input.x, 0.0, extrap);
    var depth = select(input.y, 0.0, extrap);
    var weight_height = select(1.0, 0.0, extrap);
    var weight_depth = weight_height;
    let radius = i32(presentation.smoothing.x);
    let depth_radius = max(radius - 2, 1);
    let method = select(i32(presentation.smoothing.z), 3, presentation.smoothing.y < 1e-8);
    for (var x = -radius; x <= radius; x++) { for (var y = -radius; y <= radius; y++) {
        // Exact source predicate: neither the center row nor column contributes.
        if x != 0 && y != 0 {
            let position = clamp_cell(at + vec2<i32>(x, y));
            let n = read_water(position);
            if read_geometry(position).y < 1.0 - 1e-5 && n.y > 1e-5 {
                let distance = length(vec2<f32>(position - at));
                let weight = surface_neighbour_weight(distance, radius, method, extrap, n.x, input.x);
                height += n.x * weight;
                weight_height += weight;
                if abs(x) <= depth_radius && abs(y) <= depth_radius {
                    depth += n.y * weight;
                    weight_depth += weight;
                }
            }
        }
    }}
    if weight_height > 1e-8 { height /= weight_height; }
    else if extrap { height = input.x; }
    if weight_depth > 1e-8 { depth /= weight_depth; }
    else if extrap { depth = input.y; }
    if is_border || ((boundary.flags.z & 2u) != 0u && read_geometry(at).y >= 1.0 - 1e-5) { depth = 0.0; }
    // Bed clamp (extension, off = native): smoothing may not sink a wet cell's
    // surface below the bed it covers.
    if presentation.extension.x > 0.5 && !extrap {
        height = max(height, read_geometry(at).x);
    }
    var velocity = vec2<f32>(0.0);
    var weight = 0.0;
    // Source's radius-one velocity blur is for SimGridRT only.
    for (var x = -1; x <= 1; x++) { for (var y = -1; y <= 1; y++) {
        let kernel = length(vec2<f32>(1.0) - abs(vec2<f32>(f32(x), f32(y))) / 2.0);
        velocity += read_water(clamp_cell(at + vec2<i32>(x, y))).zw * kernel;
        weight += kernel;
    }}
    velocity /= weight;
    write_water(at, vec4<f32>(height, input.yzw));
    output_surface[index(at)] = vec4<f32>(height, depth, velocity);
}

@compute @workgroup_size(8, 8)
fn compute_normals_and_reset(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = invocation_cell(id);
    if !invocation_active(id, at) { return; }
    let input = read_water(at);
    let dx = params.stepping.x;
    var normal = vec3<f32>(0.0, 0.0, 1.0);
    if input.y > 1e-5 {
        let right = vec3<f32>(dx, 0.0, read_water(at + vec2<i32>(1, 0)).x - input.x);
        let up = vec3<f32>(0.0, dx, read_water(at + vec2<i32>(0, 1)).x - input.x);
        let product = cross(right, up);
        let magnitude = length(product);
        if magnitude >= 1e-5 { normal = product / magnitude; }
    }
    store_normal(index(at), normal);
    write_water(at, vec4<f32>(read_geometry(at).x + input.y, input.yzw));
}
