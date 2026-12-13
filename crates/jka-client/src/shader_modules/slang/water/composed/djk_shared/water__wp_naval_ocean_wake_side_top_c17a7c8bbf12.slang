

float wp_naval_ocean_wake_side_top(int base, float station, bool starboard) {
    let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
    let along = station - first;
    let cell = wp_naval_ocean_wake_wake.hull_data[base + wp_naval_ocean_wake_HULL_SIDES + int(first)];
    let height = lerp(cell.xy, cell.zw, along);
    return select(starboard, height.x, height.y);
}




float wp_naval_ocean_wake_side_height(int base, float station, bool starboard, float3 local, float breadth, float3 up) {
    let top = float3(select(starboard, breadth, -breadth), wp_naval_ocean_wake_side_top(base, station, starboard), local.z);
    return max(dot(up, top - local), 0.0);
}



float wp_naval_ocean_wake_wall_end(float x, float k) {
    return atan(x) - atan(x * k) * k;
}




float4 wp_naval_ocean_wake_hull_shelter(float3 world, float3 direction, float spread) {
    var open = 1.0;
    var mirror = 0.0;
    var outward = float2(0.0);
    var dominant = 0.0;
    let wp_point = float4(world, 1.0);
    let ray = float4(direction, 0.0);
    let edge_softness = max(spread, wp_naval_ocean_wake_MIRROR_EDGE);
    let count = int(wp_naval_ocean_wake_wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * wp_naval_ocean_wake_HULL_STRIDE;
        let bound = wp_naval_ocean_wake_wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.w) {
            continue;
        }
        let across = wp_naval_ocean_wake_wake.hull_data[base + 1];
        let row_y = wp_naval_ocean_wake_wake.hull_data[base + 2];
        let row_z = wp_naval_ocean_wake_wake.hull_data[base + 3];
        let shape = wp_naval_ocean_wake_wake.hull_data[base + 4];
        let drive = wp_naval_ocean_wake_wake.hull_data[base + 5];
        let shelter = wp_naval_ocean_wake_wake.hull_data[base + 6];
        let lx = dot(across, wp_point);
        let ly = dot(row_y, wp_point);
        let lz = dot(row_z, wp_point);
        let bow = shape.w;
        let stern = shape.w + drive.w;
        let starboard = lx >= 0.0;
        let strength = shelter.x;
        let reach = shelter.y;
        
        if (!(abs(lx) < shape.z + reach && lz > bow - reach && lz < stern + reach)) {
            continue;
        }
        let first_station = (bow - shape.x) / shape.y;
        let last_station = (stern - shape.x) / shape.y;
        
        let station = clamp((lz - shape.x) / shape.y, first_station, last_station);
        let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
        let along = station - first;
        let level = clamp((ly - wp_naval_ocean_wake_PROFILE_LOWEST) / wp_naval_ocean_wake_PROFILE_LEVEL_STEP, 0.0, float(wp_naval_ocean_wake_PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(wp_naval_ocean_wake_PROFILE_LEVELS - 2));
        let rise = level - lower;
        let cell = base + wp_naval_ocean_wake_HULL_PROFILE + int(lower) * wp_naval_ocean_wake_PROFILE_STATIONS + int(first);
        let below = wp_naval_ocean_wake_wake.hull_data[cell];
        let above = wp_naval_ocean_wake_wake.hull_data[cell + wp_naval_ocean_wake_PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        let side = select(starboard, breadth.x, breadth.y);
        let out_dist = max(abs(lx) - side, 0.05);
        let up = float3(across.y, row_y.y, row_z.y);
        let wall = wp_naval_ocean_wake_side_height(base, station, starboard, float3(lx, ly, lz), side, up);
        let fade = (1.0 - smoothstep(wall * wp_naval_ocean_wake_SHELTER_FADE, wall * wp_naval_ocean_wake_SHELTER_REACH + 1e-3, out_dist)) * strength;
        
        let ratio = wall / out_dist;
        let k = 1.0 / sqrt(ratio * ratio + 1.0);
        let hidden = clamp((wp_naval_ocean_wake_wall_end((lz - bow) / out_dist, k) + wp_naval_ocean_wake_wall_end((stern - lz) / out_dist, k)) / (2.0 * wp_naval_ocean_wake_PI), 0.0, 0.5);
        let hides = hidden * fade;
        open *= 1.0 - hides;
        
        let local = float3(dot(across, ray), dot(row_y, ray), dot(row_z, ray));
        let toward = select(starboard, -local.x, local.x);
        let flat_length = max(length(local.xz), 1e-4);
        let travel = min(out_dist / max(toward, 1e-3), 4000.0);
        let hit = lz + local.z * travel;
        let hit_station = clamp((hit - shape.x) / shape.y, first_station, last_station);
        
        let top = atan2(max(wp_naval_ocean_wake_side_top(base, hit_station, starboard) - ly, 0.0), travel * flat_length) - atan2(max(local.y, 0.0), flat_length);
        let ends = smoothstep(bow - shape.y, bow + shape.y, hit) * (1.0 - smoothstep(stern - shape.y, stern + shape.y, hit));
        let met = smoothstep(-edge_softness, edge_softness, top) * smoothstep(0.0, 0.05, toward) * ends * fade;
        mirror = max(mirror, met);
        
        if (max(met, hides) > dominant) {
            dominant = max(met, hides);
            outward = normalize(across.xz * select(starboard, 1.0, -1.0) + float2(1e-6, 0.0));
        }
    }
    return float4(1.0 - open, mirror, outward);
}
