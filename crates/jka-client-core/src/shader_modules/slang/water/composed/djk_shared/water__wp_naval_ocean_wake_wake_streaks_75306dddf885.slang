


float wp_naval_ocean_wake_wake_streaks(float band, float2 world, float beam, float time) {
    let along = world / (beam * wp_naval_ocean_wake_STREAK_LENGTH);
    let braid = wp_naval_ocean_mx_noise_mx_noise_float(float3(along * 0.31 + 11.0, time * 0.02)) * 1.4
        + wp_naval_ocean_mx_noise_mx_noise_float(float3(along * 1.3 + 29.0, time * 0.04)) * 0.5;
    let across = band * wp_naval_ocean_wake_STREAKS_ACROSS + braid;
    let coarse = wp_naval_ocean_mx_noise_mx_noise_float(float3(across, along.x, along.y + time * 0.015));
    let fine = wp_naval_ocean_mx_noise_mx_noise_float(float3(across * 2.3 + 17.0, along.x * 2.6 + 5.0, along.y * 2.6 + time * 0.03));
    let flecks = wp_naval_ocean_mx_noise_mx_noise_float(float3(across * 4.1 + 41.0, along * 6.0 + time * 0.05));
    return clamp((coarse * 0.55 + fine * 0.35 + flecks * 0.25) * 1.35 + 0.5, 0.0, 1.0);
}



float wp_naval_ocean_wake_torn_foam(float cover, float pattern, float tear, float resolved) {
    let share = clamp(cover, 0.0, 1.0);
    let threshold = 1.0 - share;
    let width = max(min(tear, min(share, threshold)), 1e-4);
    return lerp(smoothstep(0.0, 1.0, share), smoothstep(threshold - width, threshold + width, pattern), resolved)
        * smoothstep(0.0, 1e-3, share);
}

struct wp_naval_ocean_wake_TrailSample {
    float foam;
    float bubbles;
    float slick;
    float young;
};wp_naval_ocean_wake_TrailSample wp_naval_ocean_wake_trail_read(float2 at, float footprint) {
    
    if (wp_naval_ocean_wake_wake.trail.x < 0.5) {
        return wp_naval_ocean_wake_TrailSample(0.0, 0.0, 0.0, 0.0);
    }
    let foam_start = wp_naval_ocean_wake_wake.shading[0].x;
    let foam_full = wp_naval_ocean_wake_wake.shading[0].y;
    let foam_cover = wp_naval_ocean_wake_wake.shading[0].z;
    let tear = wp_naval_ocean_wake_wake.shading[0].w;
    let bubble_start = wp_naval_ocean_wake_wake.shading[1].x;
    let bubble_full = wp_naval_ocean_wake_wake.shading[1].y;
    let bubble_share = wp_naval_ocean_wake_wake.shading[1].z;
    let bubble_tear = wp_naval_ocean_wake_wake.shading[1].w;
    let lobes = wp_naval_ocean_wake_wake.shading[2].x;
    let k = wp_naval_ocean_wake_wake.shading[2].y;
    let f = wp_naval_ocean_wake_wake.shading[2].z;
    let fine = wp_naval_ocean_wake_wake.shading[2].w;
    let slick_full = wp_naval_ocean_wake_wake.shading[3].x;
    let calm_share = wp_naval_ocean_wake_wake.shading[3].y;
    let residue = wp_naval_ocean_wake_wake.shading[3].z;
    var turbulence = 0.0;
    var slick = 0.0;
    
    var band = -1.0;
    var slick_band = -1.0;
    var beam = 10.0;
    var slick_beam = 10.0;
    var foam = 0.0;
    var bubbles = 0.0;
    var young = 0.0;
    var world = at;
    var strongest = -1;
    
    var slick_edge = 1.0;
    
    if (wp_naval_ocean_wake_within(at, wp_naval_ocean_wake_wake.trail_reach)) {
        
        world = at + float2(wp_naval_ocean_wake_sway(at, k, 1.3) + wp_naval_ocean_wake_sway(at.yx, k * 1.83, 4.1) * 0.5,
            wp_naval_ocean_wake_sway(at.yx, k * 1.19, 2.9) + wp_naval_ocean_wake_sway(at, k * 2.07, 0.7) * 0.5) * lobes;
        let count = int(wp_naval_ocean_wake_wake.trail.x);
        for (var i = 0; i < count; i++) {
            if (!wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[4 * wp_naval_ocean_wake_TILE_COUNT + i])) {
                continue;
            }
            let bounds = wp_naval_ocean_wake_wake.tiles[i];
            let slick_row = wp_naval_ocean_wake_wake.tiles[wp_naval_ocean_wake_TILE_COUNT + i];
            let slick_uv = (world - slick_row.xy) / wp_naval_ocean_wake_SLICK_EXTENT + 0.5;
            if (wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[3 * wp_naval_ocean_wake_TILE_COUNT + i]) && wp_naval_ocean_wake_inside_square(slick_uv)) {
                let wide = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (slick_uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0);
                let value = wide.g * wp_naval_ocean_wake_square_edge(slick_uv);
                if (value > slick) {
                    slick = value;
                    slick_band = wp_naval_ocean_wake_track_coordinate(wide.a);
                    slick_beam = max(slick_row.z, 1.0);
                }
            }
            let uv = (world - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
            if (wp_naval_ocean_wake_within(world, wp_naval_ocean_wake_wake.tiles[2 * wp_naval_ocean_wake_TILE_COUNT + i]) && wp_naval_ocean_wake_inside_square(uv)) {
                let tile = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0);
                let value = tile.r * wp_naval_ocean_wake_square_edge(uv);
                if (value > turbulence) {
                    turbulence = value;
                    strongest = i;
                    beam = max(slick_row.z, 1.0);
                }
            }
        }
        
        
        if (strongest >= 0) {
            let bounds = wp_naval_ocean_wake_wake.tiles[strongest];
            let uv = (at - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
            band = wp_naval_ocean_wake_track_coordinate(wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (uv + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0).b);
            if (band < 0.0) {
                
                
                let source = (world - bounds.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
                let there = wp_sample_level(wp_naval_ocean_wake_trail_atlas, wp_naval_ocean_wake_wake_sampler, (source + bounds.zw) / wp_naval_ocean_wake_TILES, 0.0).b;
                band = select(wp_naval_ocean_wake_track_coordinate(there) >= 0.0, wp_naval_ocean_wake_TRACK_RANGE, -1.0);
            }
        }
        let time = wp_naval_ocean_wake_wake.trail.y;
        
        let resolved = 1.0 - smoothstep(0.15, 0.6, footprint * f);
        if (turbulence > 0.01) {
            
            let coarse = 1.0 - fine;
            let eddies = wp_naval_ocean_mx_noise_mx_noise_float(float3(world * f, time * 0.05)) * (coarse * 0.56)
                + wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f * 2.4) + 17.0, time * 0.09)) * (coarse * 0.44)
                + wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f * 6.0) + 41.0, time * 0.16)) * fine;
            var pattern = clamp(eddies * 1.3 + 0.5, 0.0, 1.0);
            young = smoothstep(wp_naval_ocean_wake_YOUNG_START, wp_naval_ocean_wake_YOUNG_FULL, turbulence);
            if (band < 0.0) {
                
                young = smoothstep(wp_naval_ocean_wake_SPLASH_YOUNG, 1.0, turbulence);
            }
            var cover = smoothstep(foam_start, foam_full, turbulence) * foam_cover;
            var aerated = 1.0;
            if (band >= 0.0) {
                
                let wander = 1.0 + (wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (beam * 2.2), time * 0.01)) * 0.7
                    + wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (beam * 0.6) + 7.0, time * 0.02)) * 0.3) * wp_naval_ocean_wake_EDGE_WANDER;
                let across = band * wander;
                
                let streaks = wp_naval_ocean_wake_wake_streaks(band, world, beam, time);
                let middle = 1.0 - smoothstep(wp_naval_ocean_wake_CORE_WIDTH * 0.35, wp_naval_ocean_wake_CORE_WIDTH, across);
                let inside = 1.0 - smoothstep(0.75, 1.0, across);
                let edge = exp(-pow((across - wp_naval_ocean_wake_EDGE_AT) / wp_naval_ocean_wake_EDGE_WIDTH, 2.0));
                let old_cover = smoothstep(0.0, foam_full, turbulence)
                    * max(max(middle * wp_naval_ocean_wake_CORE_COVER, inside * wp_naval_ocean_wake_LACE_COVER), edge * wp_naval_ocean_wake_EDGE_COVER);
                
                
                pattern = lerp(streaks, lerp(pattern, streaks, wp_naval_ocean_wake_YOUNG_STREAKS), young);
                let young_cover = cover * (1.0 - smoothstep(0.35, 0.9, across) * wp_naval_ocean_wake_YOUNG_SIDES) * (1.0 - smoothstep(0.8, 1.1, across));
                cover = lerp(old_cover, max(young_cover, edge * wp_naval_ocean_wake_EDGE_COVER), young);
                
                
                let patches = smoothstep(0.2, 0.8, streaks * 0.5 + (eddies * 0.5 + 0.5) * 0.5);
                aerated = (1.0 - smoothstep(wp_naval_ocean_wake_BUBBLES_INSIDE, 1.1, across)) * lerp(1.0, lerp(0.35, 1.0, patches), 1.0 - young)
                    * lerp(wp_naval_ocean_wake_OLD_BUBBLES, 1.0, young);
            }
            if (band < 0.0) {
                
                
                
                let mottle = wp_naval_ocean_mx_noise_mx_noise_float(float3(world * (f / wp_naval_ocean_wake_SPLASH_MOTTLE) + 53.0, time * 0.03)) * 0.9
                    + eddies * 0.35;
                foam = cover * lerp(wp_naval_ocean_wake_SPLASH_THINNEST, 1.0, clamp(mottle + 0.6, 0.0, 1.0));
                pattern = clamp(mottle * 0.8 + 0.5, 0.0, 1.0);
            } else {
                foam = wp_naval_ocean_wake_torn_foam(cover, pattern, max(tear, wp_naval_ocean_wake_WAKE_TEAR), resolved);
            }
            bubbles = smoothstep(bubble_start, bubble_full, turbulence + eddies * bubble_tear) * (pattern * 0.4 + 0.6)
                * bubble_share * aerated;
        }
        
        
        if (slick > 0.01 && slick_band < 0.0) {
            slick_edge = 0.0;
        }
        if (slick > 0.01 && slick_band >= 0.0) {
            
            let wander = 1.0 + wp_naval_ocean_mx_noise_mx_noise_float(float3(world / (slick_beam * 3.1) + 23.0, time * 0.01)) * wp_naval_ocean_wake_EDGE_WANDER;
            let across = slick_band * wander;
            slick_edge = 1.0 - smoothstep(0.45, 1.0, across);
            
            let strength = smoothstep(0.0, 0.6, slick);
            let middle = 1.0 - smoothstep(wp_naval_ocean_wake_RESIDUAL_WIDTH * 0.4, wp_naval_ocean_wake_RESIDUAL_WIDTH, across);
            let streaks = wp_naval_ocean_wake_wake_streaks(slick_band * 0.5, world, slick_beam, time);
            let residual = wp_naval_ocean_wake_torn_foam(strength * middle * wp_naval_ocean_wake_RESIDUAL_COVER, streaks, tear, resolved);
            foam = max(foam, residual * (1.0 - young));
            let patches = smoothstep(0.25, 0.75, streaks);
            bubbles = max(bubbles, strength * (1.0 - smoothstep(0.2, 0.75, across)) * lerp(0.5, 1.0, patches) * residue);
        }
    }
    let calm = smoothstep(0.0, max(slick_full, 1e-6), slick) * slick_edge;
    return wp_naval_ocean_wake_TrailSample(foam, bubbles, calm * calm_share, young);
}



float wp_naval_ocean_wake_torpedo_foam(float2 at) {
    if (wp_naval_ocean_wake_wake.trail.w < 0.5) {
        return 0.0;
    }
    let uv = (at - wp_naval_ocean_wake_wake.torpedo.xy) / wp_naval_ocean_wake_WAKE_EXTENT + 0.5;
    var energy = 0.0;
    if (uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0) {
        let coverage = wp_sample_level(wp_naval_ocean_wake_torpedo_field, wp_naval_ocean_wake_wake_sampler, uv, 0.0).r;
        if (coverage > 0.01) {
            
            let time = wp_naval_ocean_wake_wake.trail.z;
            let clumps = wp_naval_ocean_mx_noise_mx_noise_float(float3(at * 0.32, time * 0.12));
            let patches = wp_naval_ocean_mx_noise_mx_noise_float(float3(at * 0.09 + 31.0, time * 0.05));
            let edge = smoothstep(0.0, 0.03, uv.x) * (1.0 - smoothstep(0.97, 1.0, uv.x)) * smoothstep(0.0, 0.03, uv.y)
                * (1.0 - smoothstep(0.97, 1.0, uv.y));
            energy = coverage * clamp(clumps * 0.55 + patches * 0.5 + 0.74, 0.3, 1.0) * edge;
        }
    }
    return energy;
}





float wp_naval_ocean_wake_hull_foam(float x, float z, float3 world) {
    var foam = 0.0;
    let wp_point = float4(world, 1.0);
    let eye = wp_naval_camera_camera.position.xyz;
    let range = max(length(float3(eye.x - x, eye.y, eye.z - z)), 1.0);
    
    let finest = range * wp_naval_ocean_wake_wake.hull.z / max(abs(eye.y) / range, 0.04) * 3.0;
    let count = int(wp_naval_ocean_wake_wake.hull.x);
    for (var i = 0; i < count; i++) {
        let base = i * wp_naval_ocean_wake_HULL_STRIDE;
        let bound = wp_naval_ocean_wake_wake.hull_data[base];
        let dx = world.x - bound.x;
        let dz = world.z - bound.y;
        if (dx * dx + dz * dz >= bound.z) {
            continue;
        }
        let shape = wp_naval_ocean_wake_wake.hull_data[base + 4];
        let drive = wp_naval_ocean_wake_wake.hull_data[base + 5];
        let lx = dot(wp_naval_ocean_wake_wake.hull_data[base + 1], wp_point);
        let lz = dot(wp_naval_ocean_wake_wake.hull_data[base + 3], wp_point);
        let width = drive.z;
        let hull_length = drive.w;
        let half = shape.z;
        if (!(abs(lx) < half + width * 3.0 && lz > shape.w - width * 3.0 - shape.y
            && lz < shape.w + hull_length + width * 3.0 + shape.y)) {
            continue;
        }
        
        let ly = dot(wp_naval_ocean_wake_wake.hull_data[base + 2], wp_point);
        let level = clamp((ly - wp_naval_ocean_wake_PROFILE_LOWEST) / wp_naval_ocean_wake_PROFILE_LEVEL_STEP, 0.0, float(wp_naval_ocean_wake_PROFILE_LEVELS - 1));
        let lower = min(floor(level), float(wp_naval_ocean_wake_PROFILE_LEVELS - 2));
        let rise = level - lower;
        let station = clamp((lz - shape.x) / shape.y, 0.0, float(wp_naval_ocean_wake_PROFILE_STATIONS - 1));
        let first = min(floor(station), float(wp_naval_ocean_wake_PROFILE_STATIONS - 2));
        let along = station - first;
        let cell = base + wp_naval_ocean_wake_HULL_PROFILE + int(lower) * wp_naval_ocean_wake_PROFILE_STATIONS + int(first);
        let below = wp_naval_ocean_wake_wake.hull_data[cell];
        let above = wp_naval_ocean_wake_wake.hull_data[cell + wp_naval_ocean_wake_PROFILE_STATIONS];
        let breadth = lerp(lerp(below.xy, below.zw, along), lerp(above.xy, above.zw, along), rise);
        
        let edge = select(lx >= 0.0, lx - breadth.x, -lx - breadth.y);
        let blurred = max(width, finest);
        let across = (edge - blurred * 0.3) / blurred;
        let wp_line = exp(-(across * across)) * smoothstep(-0.6, 0.0, edge) * (width / blurred);
        let from_bow = max((lz - shape.w) / hull_length, 0.0);
        let strength = drive.x + drive.y * (1.0 - smoothstep(0.0, wp_naval_ocean_wake_wake.hull.w, from_bow));
        let white = wp_line * strength;
        if (white > 0.01) {
            
            let time = wp_naval_ocean_wake_wake.hull.y;
            let strands = wp_naval_ocean_mx_noise_mx_noise_float(float3(x * 0.21, z * 0.21, time * 0.35));
            let flecks = wp_naval_ocean_mx_noise_mx_noise_float(float3(x * 0.63 + 5.0, z * 0.63, time * 0.8));
            
            let detail = 1.0 - smoothstep(1.5, 6.0, finest);
            let noise = (strands * 0.6 + flecks * 0.4) * detail;
            foam = max(foam, smoothstep(0.1, 0.7, white + noise * 0.6) * min(white, 0.55));
        }
    }
    return foam;
}



static const int wp_naval_ocean_wake_HULL_SIDES = wp_naval_ocean_wake_HULL_PROFILE + wp_naval_ocean_wake_PROFILE_LEVELS * wp_naval_ocean_wake_PROFILE_STATIONS;
