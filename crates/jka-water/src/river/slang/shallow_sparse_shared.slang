// Sparse-only stage variants with workgroup-memory neighbourhoods (not
// Unreal; r_riverStorageMode 1/2). Appended after shallow_sparse.wgsl and an
// invocation file. Every 8x8 workgroup lies inside one tile, so its
// neighbourhood is staged once instead of re-read per cell through the tile
// table. Reads, values and arithmetic order are those of the shallow.wgsl
// stage they replace; sparse_river_storage_modes_match_native (jka-river)
// requires a bitwise identical pool.

// ---- PrepareSurface (shallow.wgsl prepare_surface) ----
// The native smoothing radius (Presentation::half_width) is 5. Neighbours past
// SURFACE_LDS_RADIUS fall back to global reads, so larger radii stay exact.
static const int SURFACE_LDS_RADIUS = 5;

static const int SURFACE_LDS_SIDE = 18;

// Smoothing neighbours at clamp_cell(p): (height, depth), the depth zeroed
// where the neighbour is a collider. The stage tests
// `collider < 1 - 1e-5 && depth > 1e-5`; a zeroed depth fails it just the same.
groupshared float2 surface_hd[324];

// Velocity at clamp_cell(p) for the radius-1 blur (10 x 10).
groupshared float2 surface_velocity[100];

float2 surface_masked(int2 c) {
    let n = read_water(c);
    return float2(n.x, djk_select(0.0, n.y, read_geometry(c).y < 1.0 - 1e-5));
}

// Neighbour at clamp_cell(p) for a cell of the workgroup starting at `origin`.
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
                let n = surface_neighbour(origin, at + int2(x, y));
                if (n.y > 1e-5) {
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
    write_water(at, float4(height, input.yzw));
    output_surface[index(at)] = float4(height, depth, velocity);
}
