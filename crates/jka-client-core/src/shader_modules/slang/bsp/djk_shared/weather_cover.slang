#include "weather_column.slang"
// Quadratic B-spline on a common four-quad lattice, including across
// adaptive page seams. Compare before filtering so a tall wall cannot
// cast its interpolated height onto the ground.
float3 weather_kernel(float u) {
    let a = 0.5 * (1.0 - u) * (1.0 - u);
    let b = 0.5 * u * u;
    return float3(a, 1.0 - a - b, b);
}

// Extend film beneath short ledges without projecting a high walkway onto the floor.
float weather_lip_exposure(float fine, float4 heights, float2 f, float surface) {
    if (fine >= 0.99999) return 1.0;
    let lip = 1.0 - smoothstep(64.0, 128.0, max(max(heights.x, heights.y), max(heights.z, heights.w)) - surface);
    if (lip <= 0.0) return fine;
    let w = float4(1.0 - f.y, 1.0 - f.y, f.y, f.y) * float4(1.0 - f.x, f.x, 1.0 - f.x, f.x);
    let open = 1.0 - smoothstep(float4(6.0), float4(24.0), heights - surface);
    let mean = dot(w, open);
    return min(1.0, max(fine, lip * (mean + 3.0 * max(0.0, dot(w, open * open) - mean * mean))));
}

// On a big map a cell is far wider than the 8 units aimed for, and the spread filter below only reaches
// level floors, so a shelter line over sloping ground showed the cells as square steps. Blend whole cells
// there: too soft an edge looks better than steps.
static const float WEATHER_COARSE_CELL = 12.0;
float weather_coarse_slope(float local, float4 heights, float2 f, float surface, float ny, float pitch) {
    let slope = 1.0 - smoothstep(0.93, 0.99, ny);
    if (pitch <= WEATHER_COARSE_CELL || slope <= 0.0) return local;
    let w = float4(1.0 - f.y, 1.0 - f.y, f.y, f.y) * float4(1.0 - f.x, f.x, 1.0 - f.x, f.x);
    return lerp(local, dot(w, 1.0 - smoothstep(float4(6.0), float4(24.0), heights - surface)), slope);
}

float weather_surface_exposure(Texture2D<float4> field, float4 a, float4 b, float4 c, float4 d,
                               float2 f, float y, float pitch, float ny, uint width) {
    let surface = y + weather_slope_slack(ny, pitch);
    float2 moments = float2(0.0);
    if (min(min(a.z, b.z), min(c.z, d.z)) >= 0.0) {
        // All taps agree away from a roof edge. Both kernels and the low-lip
        // correction then give the same result, independent of position.
        if (max(max(a.x, b.x), max(c.x, d.x)) <= surface + 6.0) return 1.0;
        if (min(min(a.x, b.x), min(c.x, d.x)) >= surface + 24.0) return 0.0;
        // All four cells are constant. Collapse the same kernel analytically.
        let r = clamp((f - 0.5) * 4.0, -1.0, 1.0);
        let w = 0.5 + r * (1.0 - 0.5 * abs(r));
        let weights = float4(1.0 - w.y, 1.0 - w.y, w.y, w.y) * float4(1.0 - w.x, w.x, 1.0 - w.x, w.x);
        let e = 1.0 - smoothstep(float4(6.0), float4(24.0), float4(a.x, b.x, c.x, d.x) - surface);
        moments = float2(dot(e, weights), dot(e * e, weights));
    } else {
        let q = (f + 0.5) * 4.0;
        let wx = weather_kernel(frac(q.x));
        let wz = weather_kernel(frac(q.y));
        for (int j = 0; j < 3; j++) {
            for (int i = 0; i < 3; i++) {
                let k = int2(floor(q)) + int2(i - 1, j - 1);
                let t = k.y < 4 ? (k.x < 4 ? a : b) : (k.x < 4 ? c : d);
                float4 e;
                if (t.z < 0.0) {
                    let code = uint(-t.z) - 1u;
                    let side = 2u << (code & 3u);
                    let cell = (uint2(k) % 4u) * side / 4u;
                    let h = weather_quad(field, code, cell, side, width);
                    let level = y + weather_slope_slack(ny, pitch / float(side));
                    let values = 1.0 - smoothstep(float4(6.0), float4(24.0), h - level);
                    e = side == 8u ? values : float4(values[(cell.y & 1u) * 2u + (cell.x & 1u)]);
                } else {
                    e = float4(weather_exposure_from_cover(t.x, surface));
                }
                moments += float2(dot(e, float4(0.25)), dot(e, e) * 0.25) * (wx[i] * wz[j]);
            }
        }
    }
    let fine = moments.x + 2.0 * max(0.0, moments.y - moments.x * moments.x);
    return weather_lip_exposure(fine, float4(a.x, b.x, c.x, d.x), f, surface);
}

// Mip 2 stores the wider footprint after falling through elevated openings.
// Match the receiving floor before blending, including across storeys. Two floors
// a texel: height, then open fraction and clearance (`unpack`, weather/field/spread.rs).
float weather_spread_floor(float2 floor_bits, float y, float local) {
    let bits = uint(floor_bits.y);
    let clearance = float(bits >> 12u) * (40.0 / 4095.0);
    let reach = clamp(clearance * 0.8, 4.0, 32.0);
    let weight = smoothstep(2.0, 20.0, clearance) * (1.0 - smoothstep(0.4 * reach, reach, abs(floor_bits.x - y)));
    let open = float(bits & 4095u) / 4095.0;
    return lerp(local, open * (2.0 - open), weight);
}

float weather_spread_tap(Texture2D<float4> field, int2 cell, int2 last, float y, float local) {
    let t = field.Load(int3(clamp(cell, int2(0), last), 2));
    // Unoccupied floors are packed as zero. A floor can reach at most 32 units.
    if ((t.y == 0.0 || abs(t.x - y) >= 32.0) && (t.w == 0.0 || abs(t.z - y) >= 32.0)) return local;
    return weather_spread_floor(t.zw, y, weather_spread_floor(t.xy, y, local));
}

float weather_spread_amount(Texture2D<float4> field, float2 p, int2 dims, float3 world, float local) {
    if (any(dims < int2(4))) return local;
    let last = dims / 4 - int2(1);
    let q = p * 0.25 - 0.5;
    let cell = int2(floor(q));
    let f = frac(q);
    let a = weather_spread_tap(field, cell, last, world.y, local);
    let b = weather_spread_tap(field, cell + int2(1, 0), last, world.y, local);
    let c = weather_spread_tap(field, cell + int2(0, 1), last, world.y, local);
    let d = weather_spread_tap(field, cell + int2(1, 1), last, world.y, local);
    return lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
}

float weather_spread(Texture2D<float4> field, float2 p, int2 dims, float3 world, float local) {
    let amount = weather_spread_amount(field, p, dims, world, local);
    if (amount <= 0.0 || amount >= 1.0) return amount;
    let grain = weather_value_noise(world.xz / 26.0) - 0.5;
    return amount + 0.45 * amount * (1.0 - amount) * grain;
}

// Mip 3 (weather/field/shelter.rs) includes every tap of both filters.
// Return 0 or 1 for a known result and -1 where the full filter is needed.
float weather_block_exposure(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent) {
    let uv = (world.xz - min_xz) * inverse_extent;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) return 1.0;
    uint width, height;
    field.GetDimensions(width, height);
    if (min(width, height) < 64u) return -1.0;
    let block = min(uint2(uv * float2(width, height)) / 4u, uint2(width, height) / 8u * 2u - 1u);
    let levels = field.Load(int3(int2(block / 2u), 3));
    let packed = uint(levels[(block.y & 1u) * 2u + (block.x & 1u)]);
    let lower = packed & 4095u;
    let upper = packed >> 12u;
    if (lower != 0u && world.y < (float(lower) - 2048.0) * 4.0) return 0.0;
    if (upper != 4095u && world.y > (float(upper) - 2048.0) * 4.0) return 1.0;
    return -1.0;
}

bool weather_sheltered(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent) {
    return weather_block_exposure(field, world, min_xz, inverse_extent) == 0.0;
}

// 0 inside a body of water, 1 outside, blended between the wide cells of the mask.
// The conditional stays outside the function: slang_entry_cache.rs cannot index one inside a body.
#ifndef DJK_NO_WEATHER_MELT
float weather_dry(float3 world, float2 min_xz, float2 inverse_extent) {
    // Only weather snow and sand use this test. Rain and sky light still
    // reach water. Mip 1 holds two bottom/top pairs: test each cell, then blend.
    uint width, height, levels;
    rain_surface_map.GetDimensions(0u, width, height, levels);
    let uv = (world.xz - min_xz) * inverse_extent;
    if (levels > 1u && all(uv > float2(0.0)) && all(uv < float2(1.0))) {
        let last = int2(width / 2u, height / 2u) - int2(1);
        let q = uv * float2(last + int2(1)) - 0.5;
        let f = frac(q);
        float4 dry;
        for (int i = 0; i < 4; i++) {
            let water = rain_surface_map.Load(int3(clamp(int2(floor(q)) + int2(i & 1, i >> 1), int2(0), last), 1));
            dry[i] = (water.x <= world.y && world.y <= water.y) || (water.z <= world.y && world.y <= water.w) ? 0.0 : 1.0;
        }
        return smoothstep(0.0, 1.0, lerp(lerp(dry.x, dry.y, f.x), lerp(dry.z, dry.w, f.x), f.y));
    }
    return 1.0;
}
#endif

// For a wall or sloping receiver, sample the same adaptive columns as the
// full quadratic kernel on a bilinear footprint. Compare before filtering.
float weather_rain_tap(Texture2D<float4> field, float4 a, float4 b, float4 c, float4 d,
                       int2 k, float y, float slack, uint width) {
    let t = k.y < 4 ? (k.x < 4 ? a : b) : (k.x < 4 ? c : d);
    if (t.z >= 0.0) return weather_exposure_from_cover(t.x, y + slack);
    let code = uint(-t.z) - 1u;
    let side = 2u << (code & 3u);
    let cell = (uint2(k) % 4u) * side / 4u;
    let h = weather_quad(field, code, cell, side, width);
    let values = 1.0 - smoothstep(float4(6.0), float4(24.0), h - (y + slack / float(side)));
    return side == 8u ? dot(values, float4(0.25)) : values[(cell.y & 1u) * 2u + (cell.x & 1u)];
}

float weather_rain_exposure(Texture2D<float4> field, float4 a, float4 b, float4 c, float4 d,
                            float2 f, float y, float slack, uint width) {
    let q = (f + 0.5) * 4.0 - 0.5;
    let k = int2(floor(q));
    let w = frac(q);
    let e = float4(weather_rain_tap(field, a,b,c,d, k, y, slack, width),
                   weather_rain_tap(field, a,b,c,d, k + int2(1,0), y, slack, width),
                   weather_rain_tap(field, a,b,c,d, k + int2(0,1), y, slack, width),
                   weather_rain_tap(field, a,b,c,d, k + int2(1,1), y, slack, width));
    let weights = float4(1.0 - w.y, 1.0 - w.y, w.y, w.y) * float4(1.0 - w.x, w.x, 1.0 - w.x, w.x);
    let mean = dot(e, weights);
    let fine = mean + 2.0 * max(0.0, dot(e * e, weights) - mean * mean);
    return weather_lip_exposure(fine, float4(a.x, b.x, c.x, d.x), f, y + slack);
}

WeatherField weather_read_receiver(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent,
                                   float normal_y, bool need_film, bool can_pool, float exposure,
                                   bool baked, float2 floor_and_grain) {
    var result = weather_default_field();
    if (exposure == 0.0 || (exposure == 1.0 && !can_pool)) {
        result.exposure = exposure;
        return result;
    }
    let uv = (world.xz - min_xz) * inverse_extent;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) return result;

    uint width, height;
    field.GetDimensions(width, height);
    let dims = float2(width, height);
    let p = uv * dims;
    let base = int2(floor(p - 0.5));
    let f = frac(p - 0.5);
    let s00 = weather_field_load(field, base);
    let s10 = weather_field_load(field, base + int2(1, 0));
    let s01 = weather_field_load(field, base + int2(0, 1));
    let s11 = weather_field_load(field, base + int2(1, 1));
    let distance_y = abs(float4(s00.y, s10.y, s01.y, s11.y) - world.y);
    if (can_pool) {
        let weights = 1.0 - smoothstep(float4(6.0), float4(20.0), distance_y);
        let score = lerp(lerp(weather_scores(s00) * weights.x, weather_scores(s10) * weights.y, f.x),
                         lerp(weather_scores(s01) * weights.z, weather_scores(s11) * weights.w, f.x), f.y);
        result.flat_area = score.x;
        result.basin = score.y;
        if (!need_film && score.x <= 0.02 && score.y <= 0.001) {
            result.exposure = 0.0;
            return result;
        }
    }
    if (exposure < 0.0) {
        let pitch = 1.0 / (inverse_extent * dims);
        if (baked && max(pitch.x, pitch.y) <= 8.01 && normal_y >= 0.985 && all(distance_y <= float4(4.0))) {
            result.exposure = floor_and_grain.x;
        } else if (baked) {
            let slack = weather_slope_slack(normal_y, max(pitch.x, pitch.y));
            let local = weather_coarse_slope(weather_rain_exposure(field, s00, s10, s01, s11, f, world.y, slack, width),
                float4(s00.x, s10.x, s01.x, s11.x), f, world.y + slack, normal_y, max(pitch.x, pitch.y));
            let amount = weather_spread_amount(field, p, int2(width, height), world, local);
            result.exposure = amount + 0.45 * amount * (1.0 - amount) * (floor_and_grain.y - 0.5);
        } else {
            let cell = max(pitch.x, pitch.y);
            let local_exposure = weather_coarse_slope(weather_surface_exposure(field, s00, s10, s01, s11, f, world.y, cell, normal_y, width),
                float4(s00.x, s10.x, s01.x, s11.x), f, world.y + weather_slope_slack(normal_y, cell), normal_y, cell);
            result.exposure = weather_spread(field, p, int2(width, height), world, local_exposure);
        }
    }
    return result;
}

WeatherField weather_read_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent,
                                float normal_y, bool need_film, bool can_pool, float exposure) {
    return weather_read_receiver(field, world, min_xz, inverse_extent, normal_y, need_film, can_pool, exposure, false, float2(0.0));
}

WeatherField weather_sample_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent, float normal_y) {
    return weather_read_field(field, world, min_xz, inverse_extent, normal_y, true, true, -1.0);
}

// Melted weather snow (r_snowMelt) reads the globals `weather_surface`, `snow_melt_mask`
// and `camera`. A shader that includes this file without declaring them (post, RT TAA)
// defines DJK_NO_WEATHER_MELT first.
#ifndef DJK_NO_WEATHER_MELT
// MeltTheSnow's lengths in map units, at the 38 units to its metre of weather/melt.rs:
// its snow sinks 0.06 and the water's edge stands 0.005 high.
static const float WEATHER_SNOW_DEPTH = 2.28;
static const float WEATHER_MELT_LIP = 0.19;

float weather_melt_ramp(float mask, float low, float high) {
    return clamp((mask - low) / (high - low), 0.0, 1.0);
}

// The mask holds the top storey of a column in R and the one below it in G. A lower
// point takes the larger: beside a wall, G passes from one storey to another, and R
// carries the outer one across that line.
float weather_melt_mask(SamplerState linear_sampler, bool lower, float2 xz) {
    let mask = snow_melt_mask.SampleLevel(linear_sampler,
        (xz - weather_surface.occlusion_uv.xy) * weather_surface.occlusion_uv.zw, 0.0).rg;
    return lower ? max(mask.x, mask.y) : mask.x;
}

// Whether a point is below the top storey: the cells around it have cover more than a
// storey (`STOREY`, weather/field.rs) above it. `CpuField::snow_levels` splits alike.
bool weather_melt_layer(float3 world, float2 uv) {
    uint width, height;
    weather_occlusion_height.GetDimensions(width, height);
    let base = int2(floor(uv * float2(width, height) - 0.5));
    var top = -1.0e20;
    for (int i = 0; i < 4; i++) {
        let cell = weather_field_load(weather_occlusion_height, base + int2(i & 1, i >> 1));
        top = max(top, max(cell.x, cell.y));
    }
    return world.y < top - 24.0;
}

// MeltTheSnow's VertexOffsetGradient: how far the snow has sunk, as a share of its depth.
float weather_melt_sink(float mask) {
    return 0.737 * weather_melt_ramp(mask, 0.0, 0.228) + 0.263 * weather_melt_ramp(mask, 0.228, 0.656);
}

// Melting snow after V0odo0's MeltTheSnow shader graph (MIT, LICENSE-MeltTheSnow-MIT).
// The mask (weather/melt.rs) takes the place of its render texture, and all of
// the graph's curves are read from it.
// x: ground laid bare (ColorNormalBlendGradient red), y: blue meltwater tint (green),
// z: water film (the smoothness it adds, as a share of its peak).
// `relief.xy` is the snow's slope in world XZ, downhill: the graph's sunken vertices.
// `relief.zw` is the water's: its NormalFromHeight step, the raised edge of the water
// band where it meets drier ground. The map is not tessellated, so the sunken surface is found by
// walking the view ray through the snow's depth instead (`walk`; not in a vertex stage).
float3 weather_snow_melt(SamplerState linear_sampler, float3 world, bool walk, out float4 relief) {
    relief = float4(0.0);
    let uv = (world.xz - weather_surface.occlusion_uv.xy) * weather_surface.occlusion_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) return float3(0.0);
    if (all(snow_melt_mask.SampleLevel(linear_sampler, uv, 0.0).rg <= float2(0.002))) return float3(0.0);
    let lower = weather_melt_layer(world, uv);
    var mask = weather_melt_mask(linear_sampler, lower, world.xz);
    if (mask <= 0.002) return float3(0.0);
    let ray = world - camera.camera_pos_time.xyz;
    let range = length(ray);
    let near = walk ? 1.0 - smoothstep(1000.0, 2400.0, range) : 0.0;
    var at = world.xz;
    if (near > 0.0 && ray.y < 0.0) {
        let across = ray.xz * (WEATHER_SNOW_DEPTH / max(-ray.y, 0.2 * range));
        var above = weather_melt_sink(mask);
        for (uint i = 1u; i <= 8u; i++) {
            let depth = float(i) * 0.125;
            let next = weather_melt_mask(linear_sampler, lower, world.xz + across * depth);
            let gap = weather_melt_sink(next) - depth;
            if (gap <= 0.0) {
                at = world.xz + across * (depth - 0.125 * (1.0 - above / max(above - gap, 1.0e-5)));
                mask = weather_melt_mask(linear_sampler, lower, at);
                break;
            }
            above = gap;
        }
    }
    if (near > 0.0) {
        // The 8-bit brush leaves a fine fuzz along the snow line.
        mask = max(mask + 0.12 * near * (weather_value_noise(at * 1.6) - 0.5)
            * weather_melt_ramp(mask, 0.0, 0.12) * (1.0 - weather_melt_ramp(mask, 0.25, 0.45)), 0.0);
        let e = 1.0;
        let slope = float2(
            weather_melt_mask(linear_sampler, lower, at + float2(e, 0.0)) - weather_melt_mask(linear_sampler, lower, at - float2(e, 0.0)),
            weather_melt_mask(linear_sampler, lower, at + float2(0.0, e)) - weather_melt_mask(linear_sampler, lower, at - float2(0.0, e))) / (2.0 * e);
        // Snow depth lost per unit of mask.
        let sink = 3.232 * (1.0 - weather_melt_ramp(mask, 0.208, 0.248))
            + 0.614 * weather_melt_ramp(mask, 0.208, 0.248) * (1.0 - weather_melt_ramp(mask, 0.60, 0.656));
        // The step falls 0.962 over mask 0.818..0.938.
        let step = 8.02 * weather_melt_ramp(mask, 0.80, 0.836) * (1.0 - weather_melt_ramp(mask, 0.92, 0.956));
        relief = float4(slope * (WEATHER_SNOW_DEPTH * near * sink), slope * (WEATHER_MELT_LIP * near * step));
    }
    return weather_melt_curves(mask);
}

// What `weather_snow_melt` returns, from the mask alone.
float3 weather_melt_curves(float mask) {
    let bare = 0.009 * weather_melt_ramp(mask, 0.005, 0.079) + 0.925 * weather_melt_ramp(mask, 0.079, 0.298)
        + 0.017 * weather_melt_ramp(mask, 0.298, 0.48) + 0.049 * weather_melt_ramp(mask, 0.48, 1.0);
    let tint = weather_melt_ramp(mask, 0.005, 0.079) - weather_melt_ramp(mask, 0.298, 0.48);
    let water = 0.748 * weather_melt_ramp(mask, 0.238, 0.482) + 0.252 * weather_melt_ramp(mask, 0.482, 0.713)
        - weather_melt_ramp(mask, 0.713, 1.0);
    return float3(bare, tint, water);
}
#endif
