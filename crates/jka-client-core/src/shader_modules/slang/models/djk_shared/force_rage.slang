// cg_forceRageStyle 1, Bloodlust. xyz is the posed chest in render axes.
// -w packs twice (256 * scale in steps of 2 percent + 32 * flare + 2 * failing + cutout)
// plus the pulse clock in seconds. failing: 0 to 15, how far the power has run out.
// flare: 0 to 7, Force being spent.
struct RageState {
    float scale;
    float age;
    bool cutout;
    float failing;
    float flare;
};

RageState rage_state(float tag) {
    let bits = uint(-0.5 * tag);
    RageState state;
    state.scale = max(0.01, 0.02 * float(bits >> 8u));
    state.age = -tag - 2.0 * float(bits);
    state.cutout = (bits & 1u) != 0u;
    state.failing = float((bits >> 1u) & 15u) / 15.0;
    state.flare = float((bits >> 5u) & 7u) / 7.0;
    return state;
}

// Boundaries between the two lowest fields meet in three-way forks. Warp
// them in the bind pose so that the forks flex with the arms and legs.
float rage_forks(float3 p) {
    let fields = sin(p + 0.63 * sin(p.zxy * 1.7)) + 0.48 * cos(p.yzx + 0.41 * p.zxy);
    let low = min(fields.x, fields.y);
    let high = max(fields.x, fields.y);
    return min(high, max(low, fields.z)) - min(low, fields.z);
}

float rage_pulse(float x) {
    return exp(-x * x);
}

float4 rage_light(float3 domain, float footprint, float radius, float facing, float age, float failing, float flare) {
    // The second contraction follows the first by 160 ms. Delay both as
    // they travel to the extremities. The first wave reveals the veins.
    let delay = min(0.30, radius * 0.007);
    let localTime = age - delay;
    let phase = frac((localTime + 0.10) / 0.60) * 0.60 - 0.10;
    let beat = rage_pulse((phase - 0.045) / 0.053) + 0.68 * rage_pulse((phase - 0.205) / 0.044);
    let ignition = rage_pulse(localTime / 0.072);
    let release = saturate((age - 1.50) / 0.30);
    var visible = smoothstep(-0.045, 0.025, localTime)
        * (1.0 - smoothstep(0.55, 1.0, release + 0.45 * saturate(radius / 36.0)));

    let p = domain * float3(0.26, 0.26, 0.17);
    let bend = p + 0.76 * sin(1.23 * p.zxy + 0.42 * cos(2.6 * p.yzx))
        + 0.11 * sin(4.3 * p.yzx + p);
    let trunk = rage_forks(bend);
    let branch = rage_forks(2.16 * bend.yzx + 1.5);
    // The blood draws back from hands, feet and head to the chest as the rage burns out.
    let reach = 60.0 - 48.0 * failing;
    visible *= 1.0 - 0.85 * smoothstep(reach, reach + 9.0, radius + 4.0 * sin(3.1 * bend.x + 2.3 * bend.z));
    let pool = saturate(0.55 + 0.28 * (sin(p.x + p.y) + cos(1.6 * p.z - p.x)));
    let surge = beat + 0.9 * ignition + 1.1 * flare;
    let width = (0.055 + 0.049 * pool + 0.040 * surge) * (1.0 - 0.45 * failing);
    let pixel = 0.38 * footprint;
    let vein = absorb_band(trunk, width, pixel);
    let halo = absorb_band(trunk, 0.35, pixel);
    let fine = absorb_band(branch, 0.072, 2.16 * pixel) * saturate(0.18 + 1.25 * halo);

    // A short, broken electrical filament rides each pressure front.
    let tick = floor(camera.camera_pos_time.w * 24.0);
    let arc = sin(5.2 * bend.x + 3.8 * bend.z + 1.9 * tick + 2.0 * sin(7.1 * bend.y + tick));
    let crackle = smoothstep(0.25, 0.95, arc) * surge * (vein + 1.7 * fine) * (1.0 + 1.6 * failing);
    let edge = 1.0 - facing;
    let rim = edge * edge * edge * (0.3 + 0.7 * pool);
    let paths = vein + 0.68 * fine;
    var light = float3(0.105, 0.001, 0.010) * (0.42 + pool + 1.8 * halo);
    light += float3(1.0, 0.008, 0.032) * ((0.48 + 1.12 * surge) * paths
        + (0.22 + 0.46 * surge) * rim + 0.18 * surge * halo);
    light += float3(1.30, 0.28, 0.16) * crackle;
    if (FORCE_FOG_BLACK) { light *= 0.48 * smoothstep(0.36, 1.05, light.r); }
    return float4(light, saturate(0.17 + 0.16 * halo + 0.29 * paths)) * visible;
}
