// WP04 source candidate. Reference: crates/jka-client-core/src/ocean_windrow.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
static const uint WINDROW_SIZE = 256u;
static const uint WINDROW_CELLS = WINDROW_SIZE * WINDROW_SIZE;

struct WindrowParams {
    float4 map_scales[3];
    float4 wind_time;
    float4 params;
};

[[vk::binding(0, 0)]] RWStructuredBuffer<float> foam_field : register(u0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> breaker_normal : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState repeat_sampler : register(s2, space0);
[[vk::binding(3, 0)]] ConstantBuffer<WindrowParams> state : register(b3, space0);

float smooth01(float edge0, float edge1, float x) {
    let t = clamp((x-edge0)/max(edge1-edge0, 1e-5), 0.0, 1.0);
    return t*t*(3.0-2.0*t);
}

uint wrap_cell(int v) {
    let n = int(WINDROW_SIZE);
    return uint((v % n + n) % n);
}

float field_at(uint layer, int x, int y) {
    let ix = wrap_cell(x);
    let iy = wrap_cell(y);
    return foam_field[layer * WINDROW_CELLS + iy * WINDROW_SIZE + ix];
}

float sample_previous(float2 uv_in, uint layer) {
    let uv = frac(uv_in);
    let p = uv * float(WINDROW_SIZE) - float2(0.5);
    let base = int2(floor(p));
    let f = frac(p);
    let a = field_at(layer, base.x, base.y);
    let b = field_at(layer, base.x + 1, base.y);
    let c = field_at(layer, base.x, base.y + 1);
    let d = field_at(layer, base.x + 1, base.y + 1);
    return lerp(lerp(a,b,f.x), lerp(c,d,f.x), f.y);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_DispatchThreadID) {
    if (gid.x >= WINDROW_SIZE || gid.y >= WINDROW_SIZE) { return; }

    let domain = max(state.params.x, 1.0);
    let uv = (float2(gid.xy) + float2(0.5)) / float(WINDROW_SIZE);
    let world_m = uv * domain;
    let dt = clamp(state.wind_time.w, 0.0, 0.1);
    let wind = state.wind_time.xy;
    let speed = length(wind);
    let wind_activity = smooth01(8.0, 14.0, speed);
    var wind_dir = float2(1.0, 0.0);
    if (speed > 1e-4) { wind_dir = wind / speed; }
    let cross_dir = float2(-wind_dir.y, wind_dir.x);

    let along = dot(world_m, wind_dir);
    let across = dot(world_m, cross_dir);
    let spacing = lerp(42.0, 24.0, smooth01(10.0, 24.0, speed));
    let phase = 6.28318530718 * across / spacing
        + 0.62 * sin(along * 0.035 + state.wind_time.z * 0.020)
        + 0.24 * sin(along * 0.083 - state.wind_time.z * 0.014);
    let convergence_speed = min(0.80, speed * 0.035) * wind_activity;
    let cross_velocity = -sin(phase) * convergence_speed;
    let drift = wind * 0.030;
    let velocity = drift + cross_dir * cross_velocity;

    let previous_layer = uint(clamp(state.params.w, 0.0, 1.0) + 0.5);
    let next_layer = 1u - previous_layer;
    let previous_uv = (world_m - velocity * dt) / domain;
    var foam = sample_previous(previous_uv, previous_layer);

    let compression = max(cos(phase), 0.0) * wind_activity;
    foam *= 1.0 + compression * dt * 0.85;

    var breaker = 0.0;
    for (var i = 0u; i < 3u; i = i + 1u) {
        let source_uv = world_m * float2(1.0, -1.0) * state.map_scales[i].xy;
        breaker += breaker_normal.SampleLevel(repeat_sampler, float3(source_uv, float(int(i))), 0.0).w;
    }
    let source = smooth01(0.55, 1.35, breaker) * wind_activity * state.params.y;
    foam += source * dt * 0.18;

    let lifetime = max(state.params.z, 0.1);
    foam *= exp(-dt / lifetime);
    foam = clamp(foam, 0.0, 1.0);

    let cell_index = next_layer * WINDROW_CELLS + gid.y * WINDROW_SIZE + gid.x;
    foam_field[cell_index] = foam;
}
