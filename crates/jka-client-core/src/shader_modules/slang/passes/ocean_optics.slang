// Ocean optics: scene capture through water volumes and the glass background (ocean/optics.rs).
// OPTICS_MSAA: multisampled scene inputs.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#ifdef OPTICS_MSAA
float4 textureLoad(Texture2DMS<float4> tex, int2 p, int index) { return tex.Load(p, index); }
uint2 textureDimensions(Texture2DMS<float4> tex) { uint w, h, samples; tex.GetDimensions(w, h, samples); return uint2(w, h); }
#endif
#ifdef OPTICS_MSAA
float textureLoad(Texture2DMS<float> tex, int2 p, int index) { return tex.Load(p, index); }
uint textureNumSamples(Texture2DMS<float> tex) { uint w, h, samples; tex.GetDimensions(w, h, samples); return samples; }
uint textureNumSamples(Texture2DMS<float4> tex) { uint w, h, samples; tex.GetDimensions(w, h, samples); return samples; }
#endif
struct SkyFogRegion {
    float4 bounds;
    float4 plane;
    float4 segments[16];
};
struct Optics {
    float4x4 inverse_view_projection;
    float4 eye;
    float4 forward;
    float4 fog;
    float4 params;
    float4 minimum[32];
    float4 maximum[32];
    SkyFogRegion sky_regions[32];
    float4 sky_info;
};
struct OceanRenderSettings {
    float4 map_scales[3];
    float4 ocean_info;
    float4 sun_direction_intensity;
    float4 authored_bounds;
    float4 authored_plane;
    float4 mask_ranges[32];
    float4 mask_bounds[32];
    uint4 mask_tiles[32];
    float4 mask_triangles[1024];
    uint4 mask_fine_tiles[512];
};
struct Capture {
    [[vk::location(0)]] float4 color : TEXCOORD0;
    [[vk::location(1)]] float depth : TEXCOORD1;
};
struct OpticalSample {
    float4 color;
    float depth;
};
Capture djk_make_Capture(float4 v_color, float v_depth) { Capture r = (Capture)0; r.color = v_color; r.depth = v_depth; return r; }
#ifdef OPTICS_MSAA
[[vk::binding(0, 0)]] Texture2DMS<float4> scene_color : register(t0, space0);
[[vk::binding(2, 0)]] Texture2DMS<float> scene_depth : register(t2, space0);
#else
[[vk::binding(0, 0)]] Texture2D<float4> scene_color : register(t0, space0);
[[vk::binding(2, 0)]] Texture2D<float> scene_depth : register(t2, space0);
#endif
[[vk::binding(3, 0)]] ConstantBuffer<Optics> optics : register(b3, space0);
[[vk::binding(3, 1)]] ConstantBuffer<OceanRenderSettings> ocean : register(b3, space1);
static const uint OCEAN_MAX_SPANS = 8u;
static float2[8] g_spans = (float2[8])0;
static uint g_span_count = (uint)0;
static float g_eye_depth = (float)0;
static const float MASK_DRY_DEPTH = 128.0;
static const int MASK_FINE_AXIS = 32;
float2 interval(float3 a, float3 delta, float3 lo, float3 hi);
void note_eye_depth(float top, float delta_y, float span_x, bool first);
void add_span(float2 span, float top, float delta_y);
float2 mask_triangle_interval(float2 a, float2 b, float2 c, float2 origin, float2 direction, float2 span);
float2 sky_fog_clip(float2 span, float origin, float delta, float limit);
float2 sky_fog_column(float2 span, float2 origin, float2 delta, float4 wall);
void add_sky_ocean_spans(float3 delta);
uint mask_segment_class(int slot, float2 origin, float2 direction, float2 span);
void add_masked_spans(int slot, float2 span, float top, float3 delta);
OpticalSample capture_sample(float2 uv, float depth, float3 sample_color);
OpticalSample capture_pixel(float4 p);
[shader("vertex")]
float4 vs_main(uint id : SV_VulkanVertexID) : SV_Position {
let xy = float2(float((id << 1u) & 2u), float(id & 2u));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}
float2 interval(float3 a, float3 delta, float3 lo, float3 hi) {
var near = 0.0;
    var far = 1.0;
    for (var axis = 0u; axis < 3u; axis += 1u) {
        if ((abs(delta[axis]) < 0.00001)) {
            if ((a[axis] < lo[axis] || a[axis] > hi[axis])) { return float2(1.0, 0.0); }
        } else {
            let t0 = (lo[axis] - a[axis]) / delta[axis];
            let t1 = (hi[axis] - a[axis]) / delta[axis];
            near = max(near, min(t0, t1));
            far = min(far, max(t0, t1));
        }
    }
    return float2(near, far);
}
void note_eye_depth(float top, float delta_y, float span_x, bool first) {
let depth = max(top - (optics.eye.y + delta_y * span_x), 0.0);
    if ((optics.eye.y > top)) {
        g_eye_depth = djk_select(min(g_eye_depth, depth), depth, first);
    } else {
        g_eye_depth = max(g_eye_depth, depth);
    }
}
void add_span(float2 span, float top, float delta_y) {
if ((span.y <= span.x)) {
        return;
    }
    if ((g_span_count >= OCEAN_MAX_SPANS)) {
        g_spans[OCEAN_MAX_SPANS - 1u] = float2(
            min(g_spans[OCEAN_MAX_SPANS - 1u].x, span.x),
            max(g_spans[OCEAN_MAX_SPANS - 1u].y, span.y)
        );
        note_eye_depth(top, delta_y, span.x, false);
        return;
    }
    let first_span = g_span_count == 0u;
    var j = g_span_count;
    while (true) {
        if ((j == 0u)) { break; }
        if ((g_spans[j - 1u].x <= span.x)) { break; }
        g_spans[j] = g_spans[j - 1u];
        j -= 1u;
    }
    g_spans[j] = span;
    g_span_count += 1u;
    note_eye_depth(top, delta_y, span.x, first_span);
}
float2 mask_triangle_interval(float2 a, float2 b, float2 c, float2 origin, float2 direction, float2 span) {
let miss = float2(1.0, 0.0);
    let tolerance = 0.75;
    let p0 = origin + direction * span.x;
    let p1 = origin + direction * span.y;
    let lo = min(a, min(b, c)) - float2(tolerance);
    let hi = max(a, max(b, c)) + float2(tolerance);
    if ((any(max(p0, p1) < lo) || any(min(p0, p1) > hi))) {
        return miss;
    }
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if ((abs(area) < 1.0e-4)) {
        return miss;
    }
    let winding = djk_select(-1.0, 1.0, area > 0.0);
    var t = span;
    for (var edge_index = 0u; edge_index < 3u; edge_index += 1u) {
        var start = a;
        var finish = b;
        if ((edge_index == 1u)) {
            start = b;
            finish = c;
        } else if ((edge_index == 2u)) {
            start = c;
            finish = a;
        }
        let edge = finish - start;
        let inv_length = 1.0 / max(length(edge), 1.0e-4);
        let at_origin = winding * (edge.x * (origin.y - start.y) - edge.y * (origin.x - start.x)) * inv_length + tolerance;
        let slope = winding * (edge.x * direction.y - edge.y * direction.x) * inv_length;
        if ((abs(slope) < 1.0e-9)) {
            if ((at_origin < 0.0)) {
                return miss;
            }
        } else {
            let bound = -at_origin / slope;
            if ((slope > 0.0)) {
                t.x = max(t.x, bound);
            } else {
                t.y = min(t.y, bound);
            }
        }
    }
    return t;
}
float2 sky_fog_clip(float2 span, float origin, float delta, float limit) {
if ((abs(delta) < 1.0e-7)) {
        return djk_select(span, float2(1.0, 0.0), origin > limit);
    }
    let t = (limit - origin) / delta;
    if ((delta > 0.0)) {
        return float2(span.x, min(span.y, t));
    }
    return float2(max(span.x, t), span.y);
}
float2 sky_fog_column(float2 span, float2 origin, float2 delta, float4 wall) {
let side = uint(round(wall.w));
    var result = span;
    if ((side == 1u || side == 2u)) {
        result = sky_fog_clip(result, origin.x * djk_select(1.0, -1.0, side == 2u),
            delta.x * djk_select(1.0, -1.0, side == 2u),
            wall.x * djk_select(1.0, -1.0, side == 2u) + 2.0);
        result = sky_fog_clip(result, -origin.y, -delta.y, -wall.y);
        result = sky_fog_clip(result, origin.y, delta.y, wall.z);
    } else if ((side == 3u || side == 4u)) {
        result = sky_fog_clip(result, origin.y * djk_select(1.0, -1.0, side == 4u),
            delta.y * djk_select(1.0, -1.0, side == 4u),
            wall.x * djk_select(1.0, -1.0, side == 4u) + 2.0);
        result = sky_fog_clip(result, -origin.x, -delta.x, -wall.y);
        result = sky_fog_clip(result, origin.x, delta.x, wall.z);
    } else {
        return float2(1.0, 0.0);
    }
    return result;
}
void add_sky_ocean_spans(float3 delta) {
let origin = optics.eye.xz;
    let direction = delta.xz;
    for (var i = 0u; i < uint(optics.sky_info.x); i += 1u) {
        let top = optics.sky_regions[i].plane.x;
        let above_floor = sky_fog_clip(float2(0.0, 1.0), -optics.eye.y, -delta.y, -optics.sky_regions[i].plane.w);
        let wet = sky_fog_clip(above_floor, optics.eye.y, delta.y, top);
        if ((wet.y <= wet.x)) { continue; }
        for (var j = 0u; j < uint(optics.sky_regions[i].plane.y); j += 1u) {
            let seg = optics.sky_regions[i].segments[j];
            let span = sky_fog_column(wet, origin, direction, seg);
            if ((span.y > span.x)) { add_span(span, top, delta.y); }
        }
        let corners = uint(round(optics.sky_regions[i].plane.z));
        for (var c = 0u; c < 4u; c += 1u) {
            if (((corners & (1u << c)) == 0u)) { continue; }
            let right = (c & 1u) != 0u;
            let far = (c & 2u) != 0u;
            let x_edge = djk_select(optics.sky_regions[i].bounds.x, optics.sky_regions[i].bounds.z, right);
            let z_edge = djk_select(optics.sky_regions[i].bounds.y, optics.sky_regions[i].bounds.w, far);
            var span = sky_fog_clip(wet, origin.x * djk_select(1.0, -1.0, right),
                direction.x * djk_select(1.0, -1.0, right), x_edge * djk_select(1.0, -1.0, right));
            span = sky_fog_clip(span, origin.y * djk_select(1.0, -1.0, far),
                direction.y * djk_select(1.0, -1.0, far), z_edge * djk_select(1.0, -1.0, far));
            if ((span.y > span.x)) { add_span(span, top, delta.y); }
        }
    }
}
uint mask_segment_class(int slot, float2 origin, float2 direction, float2 span) {
let bounds = ocean.mask_bounds[slot];
    let axis = float(MASK_FINE_AXIS);
    let size = max((bounds.zw - bounds.xy) / axis, float2(1.0e-4));
    let p0 = (origin + direction * span.x - bounds.xy) / size;
    let p1 = (origin + direction * span.y - bounds.xy) / size;
    var cell = int2(clamp(floor(p0), float2(0.0), float2(axis - 1.0)));
    let last = int2(clamp(floor(p1), float2(0.0), float2(axis - 1.0)));
    let d = p1 - p0;
    let step = int2(djk_select(float2(-1.0), float2(1.0), d >= float2(0.0)));
    let next_edge = float2(cell) + djk_select(float2(0.0), float2(1.0), d >= float2(0.0));
    let inv = 1.0 / max(abs(d), float2(1.0e-6));
    var t_max = abs(next_edge - p0) * inv;
    let t_delta = inv;
    var seen = 0u;
    for (var i = 0u; i < 64u; i += 1u) {
        let tile = uint(cell.y * MASK_FINE_AXIS + cell.x);
        let word = uint(slot) * 64u + (tile >> 4u);
        let code = (ocean.mask_fine_tiles[word >> 2u][word & 3u] >> ((tile & 15u) * 2u)) & 3u;
        if ((code == 0u)) { return 0u; }
        seen |= code;
        if ((seen == 3u)) { return 0u; }
        if ((all(cell == last))) { return seen; }
        if ((t_max.x < t_max.y)) {
            cell.x += step.x;
            t_max.x += t_delta.x;
        } else {
            cell.y += step.y;
            t_max.y += t_delta.y;
        }
        if ((any(cell < int2(0)) || any(cell >= int2(MASK_FINE_AXIS)))) { return 0u; }
    }
    return 0u;
}
void add_masked_spans(int slot, float2 span, float top, float3 delta) {
let range = ocean.mask_ranges[slot];
    let count = uint(range.y);
    let first = uint(range.x);
    let bounds = ocean.mask_bounds[slot];
    let origin = optics.eye.xz;
    var inner = sky_fog_clip(span, -origin.x, -delta.x, -bounds.x);
    inner = sky_fog_clip(inner, origin.x, delta.x, bounds.z);
    inner = sky_fog_clip(inner, -origin.y, -delta.z, -bounds.y);
    inner = sky_fog_clip(inner, origin.y, delta.z, bounds.w);
    if ((inner.y <= inner.x)) { return; }
    let crossed = mask_segment_class(slot, origin, delta.xz, inner);
    if ((crossed == 2u)) { add_span(inner, top, delta.y); return; }
    if ((crossed == 1u)) { return; }
    float2 runs[8] = {};
    var run_count = 0u;
    for (var i = 0u; i < count; i = i + 1u) {
        let t0 = ocean.mask_triangles[(first + i) * 2u];
        let t1 = ocean.mask_triangles[(first + i) * 2u + 1u];
        let piece = mask_triangle_interval(t0.xy, t0.zw, t1.xy, optics.eye.xz, delta.xz, span);
        if ((piece.y <= piece.x)) {
            continue;
        }
        var merged = piece;
        var kept = 0u;
        for (var k = 0u; k < run_count; k = k + 1u) {
            let run = runs[k];
            if ((run.y >= merged.x - 1.0e-4 && run.x <= merged.y + 1.0e-4)) {
                merged = float2(min(merged.x, run.x), max(merged.y, run.y));
            } else {
                runs[kept] = run;
                kept += 1u;
            }
        }
        if ((kept < 8u)) {
            runs[kept] = merged;
            kept += 1u;
        } else {
            runs[7u] = float2(min(runs[7u].x, merged.x), max(runs[7u].y, merged.y));
        }
        run_count = kept;
    }
    for (var k = 0u; k < run_count; k = k + 1u) {
        add_span(runs[k], top, delta.y);
    }
}
OpticalSample capture_sample(float2 uv, float depth, float3 sample_color) {
let h = mul(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), depth, 1.0), optics.inverse_view_projection);
    let world = h.xyz / h.w;
    let delta = world - optics.eye.xyz;
    let ray_length = length(delta);
    var color = sample_color;
    g_span_count = 0u;
    g_eye_depth = 0.0;
    for (var i = 0u; i < min(uint(optics.params.w), 32u); i += 1u) {
        let lo = optics.minimum[i].xyz;
        let hi = optics.maximum[i].xyz;
        let slot = int(round(optics.minimum[i].w)) - 1;
        let candidate = interval(optics.eye.xyz, delta, lo, hi);
        let span = sky_fog_clip(candidate, optics.eye.y, delta.y, hi.y);
        if ((span.y > span.x)) {
            if ((slot >= 0 && slot < 32)) {
                add_masked_spans(slot, span, hi.y, delta);
                add_span(sky_fog_clip(span, optics.eye.y, delta.y, hi.y - MASK_DRY_DEPTH), hi.y, delta.y);
            } else {
                add_span(span, hi.y, delta.y);
            }
        }
    }
    if ((depth > 0.0)) {
        add_sky_ocean_spans(delta);
    }
    var eye_depth = g_eye_depth;
    var water_fraction = 0.0;
    var end = 0.0;
    for (var i = 0u; i < g_span_count; i += 1u) {
        water_fraction += max(g_spans[i].y - max(g_spans[i].x, end), 0.0);
        end = max(end, g_spans[i].y);
    }
    if ((depth <= 0.0 && delta.y < 0.0)) {
        for (var i = 0u; i < uint(optics.sky_info.x); i += 1u) {
            if ((optics.eye.y > optics.sky_regions[i].plane.x)) {
                water_fraction = 1.0;
                eye_depth = 0.0;
            }
        }
    }
    if ((water_fraction > 0.0)) {
        let ratios = float3(38.0/7.5, 38.0/22.0, 1.0);
        let transmission = exp2(-4.321928 * ratios * ray_length * water_fraction / max(optics.fog.w, 1.0));
        let downwelling = exp2(-4.321928 * ratios * eye_depth / max(optics.params.x, 1.0));
        color = color * transmission + optics.fog.rgb * downwelling * (1.0 - transmission);
    }
    OpticalSample djk_out = (OpticalSample)0;
    djk_out.color = float4(color, 1.0);
    djk_out.depth = djk_select(max(dot(delta, optics.forward.xyz), 0.0), 1000000.0, depth <= 0.0);
    return djk_out;
}
OpticalSample capture_pixel(float4 p) {
let pixel = int2(p.xy);
    let uv = p.xy / float2(textureDimensions(scene_color));
#ifdef OPTICS_MSAA
    let sample_count = textureNumSamples(scene_depth);
    let first_depth = textureLoad(scene_depth, pixel, 0);
    var min_depth = first_depth;
    var max_depth = first_depth;
    for (var i = 1u; i < sample_count; i += 1u) {
        let d = textureLoad(scene_depth, pixel, int(i));
        min_depth = min(min_depth, d);
        max_depth = max(max_depth, d);
    }
    if ((max_depth - min_depth <= 0.00001)) {
        return capture_sample(uv, first_depth, textureLoad(scene_color, pixel, 0).rgb);
    }
    OpticalSample djk_out = (OpticalSample)0;
    djk_out.color = float4(0.0);
    djk_out.depth = 1000000.0;
    for (var i = 0u; i < sample_count; i += 1u) {
        let djk_sample = capture_sample(
            uv,
            textureLoad(scene_depth, pixel, int(i)),
            textureLoad(scene_color, pixel, int(i)).rgb
        );
        djk_out.color += djk_sample.color;
        djk_out.depth = min(djk_out.depth, djk_sample.depth);
    }
    djk_out.color = float4(djk_out.color.rgb / float(sample_count), 1.0);
    return djk_out;
#else
    return capture_sample(
        uv,
        textureLoad(scene_depth, pixel, 0),
        textureLoad(scene_color, pixel, 0).rgb
    );
#endif
}
[shader("fragment")]
Capture fs_capture(float4 p : SV_Position) {
let djk_sample = capture_pixel(p);
    return djk_make_Capture(djk_sample.color, djk_sample.depth);
}
[shader("fragment")]
float4 fs_glass_background(float4 p : SV_Position) : SV_Target0 {
let djk_sample=capture_pixel(p);
    return float4(djk_sample.color.rgb,min(djk_sample.depth,60000.0));
}
