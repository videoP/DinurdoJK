// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: rain.wgsl + weather_surface.wgsl splash dependency closure
static const float WEATHER_NO_COVER = -1.0e19;
static const float WEATHER_PI = 3.14159265359;
static const float WEATHER_SHELTER_GAIN = 2.0;
float weather_hash12(float2 p) {
    let p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    let q = p3 + float3(dot(p3, p3.yzx + float3(33.33)));
    return frac((q.x + q.y) * q.z);
}
float weather_value_noise(float2 p) {
    let cell = floor(p);
    let f = frac(p);
    let u = f * f * f * (f * (f * 6.0 - float2(15.0)) + float2(10.0));
    let n00 = weather_hash12(cell);
    let n10 = weather_hash12(cell + float2(1.0, 0.0));
    let n01 = weather_hash12(cell + float2(0.0, 1.0));
    let n11 = weather_hash12(cell + float2(1.0, 1.0));
    return lerp(lerp(n00, n10, u.x), lerp(n01, n11, u.x), u.y);
}
float weather_relief(float2 world_xz) {
    let rotation = float2x2(0.8, -0.6, 0.6, 0.8);
    var p = world_xz / 210.0;
    let n0 = weather_value_noise(p);
    p = mul(rotation, p) * 2.37 + float2(17.3, 5.1);
    let n1 = weather_value_noise(p);
    p = mul(rotation, p) * 2.41 + float2(3.7, 11.9);
    let n2 = weather_value_noise(p);
    return 0.62 * n0 + 0.26 * n1 + 0.12 * n2;
}
float weather_puddle_cluster(float2 world_xz) {
    return weather_value_noise(world_xz / 900.0 + float2(31.7, 7.3));
}
struct WeatherField {
    float exposure;  // 1 open sky above the fragment, 0 fully covered
    float flat_area; // scattered-puddle suitability of the surface under the fragment
    float basin;     // enclosed-terrace score (major puddles)

};WeatherField weather_default_field() {
    WeatherField field;
    field.exposure = 1.0;
    field.flat_area = 0.0;
    field.basin = 0.0;
    return field;
}
struct WeatherPuddle {
    float coverage; // 1 under standing water, ~4 unit soft shoreline
    float depth;    // 0 at the shore, 1 in the deepest water
    float damp;     // wet margin: 1 at the shoreline, fading result_out ~20 units beyond it

};WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount) {
    WeatherPuddle puddle;
    puddle.coverage = 0.0;
    puddle.depth = 0.0;
    puddle.damp = 0.0;

    var level = 0.0;
    if (field.basin > 0.001) {
        level = field.basin * (0.14 + 1.6 * accumulation);
    }
    if (field.flat_area > 0.02 && scatter_amount > 0.01) {
        let eligibility = smoothstep(0.05, 0.6, field.flat_area);
        let amount = sqrt(smoothstep(0.0, 1.0, scatter_amount));
        let cluster = weather_puddle_cluster(world_xz);
        let scatter_level = amount * (0.235 + 0.15 * accumulation + (cluster - 0.5) * 0.14);
        level = max(level, scatter_level * eligibility);
    }
    if (level <= 0.001) {
        return puddle;
    }

    let submerged = level - weather_relief(world_xz);
    // The shoreline and depth windows have to fit inside the submergence a level
    // can actually produce. On open flat ground `level` peaks near 0.42 while the
    // relief averages 0.5 with a deviation of 0.15, so a wet pixel there is only
    // 0.05..0.15 submerged: windows of 0.22 and 0.35 put the whole puddle inside
    // its own shoreline ramp. Coverage never passed about 0.5, which in turn left
    // the reflection normal a third of the way to the water, the roughness near
    // 0.09 instead of 0.012 and the ripples at half strength - every scattered
    // puddle a strong wet patch rather than water. Sized to the range that exists
    // these are still soft in world terms (the relief moves about 0.003 per unit,
    // so 0.055 spans roughly 19 units) while the interior now commits. Basins,
    // whose level reaches 1.74, are unaffected: they already saturated.
    puddle.coverage = smoothstep(0.0, 0.055, submerged);
    puddle.depth = clamp(submerged / 0.10, 0.0, 1.0);
    // The damp margin keeps its full reach. That wide soft wet ring outside the
    // water, not a wide shoreline, is what stops a puddle ending on a visible line.
    puddle.damp = smoothstep(-0.18, 0.0, submerged);
    return puddle;
}
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;

};

struct RainParticle {
    float4 position_state;
    float4 velocity_age;
    float4 misc;

};

struct RainRenderUniform {
    float4 appearance; // streak length world units, feather width world units, opacity, splash size world units
    float4 splash;     // splash duration, splash cutoff, viewport height, puddle accumulation
    float4 color;
    float4 look;       // scattered puddle amount, camera underwater, fast vertex A/B, splash style
    float4 splash_light; // direction toward sun, strength

};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera;
[[vk::binding(0, 1)]] StructuredBuffer<RainParticle> particles;
[[vk::binding(1, 1)]] ConstantBuffer<RainRenderUniform> rain;

struct DropOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float across : TEXCOORD0;
    [[vk::location(1)]] float along : TEXCOORD1;
    [[vk::location(2)]] float opacity : TEXCOORD2;

};

[shader("vertex")]
DropOut vs_drop(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    DropOut result_out;
    let particle = particles[instance_index];
    // Under water every drop is above the surface; none of it is visible from below.
    if (rain.look.y > 0.5 || particle.position_state.w < 0.5 || particle.position_state.w > 1.5) {
        result_out.position = float4(2.5, 2.5, 0.0, 1.0);
        result_out.across = 0.0;
        result_out.along = 0.0;
        result_out.opacity = 0.0;
        return result_out;
    }

    let position = particle.position_state.xyz;
    if (rain.look.z > 0.5) {
        // Reject obviously invisible drops before velocity normalization, width
        // reconstruction, cross products and smoothstep work. A generous clip
        // margin retains streaks whose center is just outside the viewport.
        let center_clip = mul(camera.view_proj, float4(position, 1.0));
        let clip_margin = max(center_clip.w, 0.0) * 1.35;
        if (center_clip.w <= 0.01
            || abs(center_clip.x) > clip_margin
            || abs(center_clip.y) > clip_margin) {
            result_out.position = float4(2.5, 2.5, 0.0, 1.0);
            result_out.across = 0.0;
            result_out.along = 0.0;
            result_out.opacity = 0.0;
            return result_out;
        }
    }
    let speed = max(length(particle.velocity_age.xyz), 1.0);
    let velocity = particle.velocity_age.xyz / speed;

    let to_camera_raw = camera.camera_pos_time.xyz - position;
    let to_camera_len = max(length(to_camera_raw), 0.001);
    let distance = to_camera_len;

    // The drop's dimensions are physical/world-space; perspective makes nearby
    // drops larger and distant ones smaller. Two limits keep that from looking
    // wrong. A drop right at the lens would smear across a quarter of the screen
    // as a long sideways streak, so a streak may cover at most ~10% of the screen
    // height. And a drop far away would shrink below a pixel and vanish, leaving
    // the middle distance empty, so it is never thinner than about a pixel (its
    // opacity gives back part of the width it gained, so it stays a fine line).
    let focal = max(camera.view_proj[1][1], 0.1);
    let pixel_world = 2.0 * distance / (focal * max(rain.splash.z, 1.0));
    let length_world = min(
        rain.appearance.x * clamp(speed / 1650.0, 0.96, 1.04),
        0.20 * distance / focal
    );
    let width_world = max(rain.appearance.y, pixel_world * 1.25);
    let half_streak = velocity * length_world * 0.5;
    let to_camera = to_camera_raw / to_camera_len;
    var side_world = cross(velocity, to_camera);
    if (dot(side_world, side_world) < 1e-6) {
        side_world = cross(velocity, float3(1.0, 0.0, 0.0));
        if (dot(side_world, side_world) < 1e-6) {
            side_world = cross(velocity, float3(0.0, 0.0, 1.0));
        }
    }
    side_world = normalize(side_world);
    let half_width = side_world * width_world * 0.5;

    var endpoint_world = position - half_streak;
    var side = -1.0;
    var along = 0.0;
    switch (vertex_index) {
        case 0u: { endpoint_world = position - half_streak; side = -1.0; along = 0.0;  break; }
        case 1u: { endpoint_world = position + half_streak; side = -1.0; along = 1.0;  break; }
        case 2u: { endpoint_world = position - half_streak; side =  1.0; along = 0.0;  break; }
        default: { endpoint_world = position + half_streak; side =  1.0; along = 1.0;  break; }
    }

    let clip = mul(camera.view_proj, float4(endpoint_world + half_width * side, 1.0));
    if (clip.w <= 0.01) {
        result_out.position = float4(2.5, 2.5, 0.0, 1.0);
        result_out.across = 0.0;
        result_out.along = 0.0;
        result_out.opacity = 0.0;
        return result_out;
    }

    // Fade drops result_out as they near the lens, and keep the middle distance readable:
    // thin drops keep most of their opacity and gain a little with range to make
    // up for the haze that would otherwise swallow them.
    let near_fade = smoothstep(48.0, 80.0, distance);
    let distance_fade = 1.0 - smoothstep(1500.0, 2300.0, distance);
    let thinness = rain.appearance.y / width_world;
    let mid_range = 1.0 + 0.55 * smoothstep(250.0, 800.0, distance);
    result_out.position = clip;
    result_out.across = side;
    result_out.along = along;
    result_out.opacity = rain.color.a * rain.appearance.z * near_fade * distance_fade
        * lerp(1.0, sqrt(thinness), 0.6) * mid_range;
    return result_out;
}

[shader("fragment")]
float4 fs_drop(DropOut input) : SV_Target0 {
    let across_abs = abs(input.across);
    // World-space width defines the actual quad. fwidth only makes the coverage
    // transition stable/soft in pixel space; it does not change drop dimensions.
    let aa = clamp(fwidth(input.across) * 1.35, 0.035, 0.22);
    let bright_core = 1.0 - smoothstep(0.38 - aa, 0.66 + aa, across_abs);
    let soft_feather = (1.0 - smoothstep(0.48 - aa, 1.0, across_abs)) * 0.48;
    let profile = max(bright_core, soft_feather);

    let head = smoothstep(0.0, 0.09, input.along);
    let tail = 1.0 - smoothstep(0.70, 1.0, input.along);
    let alpha = input.opacity * profile * lerp(0.62, 1.0, head * tail);
    if (alpha < 0.003) {
        discard;
    }
    return float4(rain.color.rgb, alpha);
}

struct SplashOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float age : TEXCOORD1;
    [[vk::location(2)]] float2 world_xz : TEXCOORD2;
    // Flat-area score and basin score of the surface the drop landed on.
    [[vk::location(3)]] float2 field : TEXCOORD3;
    // Layer (surface, crown, jet), per-impact phase, distance fade.
    [[vk::location(4)]] float3 effect : TEXCOORD4;
    [[vk::location(5)]] float3 incident : TEXCOORD5;
    [[vk::location(6)]] float3 normal : TEXCOORD6;

};

[shader("vertex")]
SplashOut vs_splash(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    SplashOut result_out;
    let particle = particles[instance_index];
    let age = clamp(particle.velocity_age.w / max(rain.splash.x, 0.001), 0.0, 1.0);
    // The outgoing ring lasts longer than the airborne droplets.
    let burst = rain.look.w > 2.5 ? particle.velocity_age.w / 0.26 : age;
    let layer = vertex_index / 6u;
    if (rain.look.y > 0.5 || particle.position_state.w < 1.5 || age >= 1.0 ||
        (layer == 1u && burst >= 0.30) || (layer == 2u && (burst <= 0.10 || burst >= 0.44))) {
        result_out.effect = float3(0.0);
        result_out.incident = float3(0.0);
        result_out.normal = float3(0.0);
        result_out.position = float4(2.5, 2.5, 0.0, 1.0);
        result_out.local = float2(0.0);
        result_out.age = 1.0;
        result_out.world_xz = float2(0.0);
        result_out.field = float2(0.0);
        return result_out;
    }

    float2 corners[6] = {
        float2(-1.0, -1.0),
        float2( 1.0, -1.0),
        float2(-1.0,  1.0),
        float2(-1.0,  1.0),
        float2( 1.0, -1.0),
        float2( 1.0,  1.0)};
    let local = corners[vertex_index % 6u];
    let n = particle.velocity_age.xyz;
    let tangent = normalize(float3(n.y, -n.x, 0.0));
    let bitangent = cross(tangent, n);
    let seed = frac(float(instance_index) * 0.618034 + particle.misc.x * 0.37);
    // Keep the original range at full strength. All layers fade together
    // from the same world-space impact, even while the camera moves.
    let range = rain.splash.y;
    let distance = length(camera.camera_pos_time.xyz - particle.position_state.xyz);
    let fade = 1.0 - smoothstep(range / 1.5, range, distance);
    result_out.effect = float3(float(layer), seed, fade);
    var size = rain.appearance.w * lerp(0.35, 1.0, age);
    var lift = 0.0;
    if (rain.look.w > 1.5) {
        size = rain.appearance.w * lerp(0.65, 1.0, seed);
        // The crown and jet leave the contact plane in separate ballistic arcs.
        if (layer == 1u) {
            let t = burst / 0.30;
            lift = size * 0.17 * 4.0 * t * (1.0 - t);
            size *= 0.78;
        } else if (layer == 2u) {
            let t = (burst - 0.10) / 0.34;
            lift = size * 0.26 * 4.0 * t * (1.0 - t);
            size *= 0.18;
        }
    }
    let world = particle.position_state.xyz + n * (0.65 + lift)
        + (local.x * tangent + local.y * bitangent) * size;
    result_out.position = mul(camera.view_proj, float4(world, 1.0));
    result_out.incident = world - camera.camera_pos_time.xyz;
    result_out.normal = n;
    result_out.local = local;
    result_out.age = layer == 0u ? age : burst;
    result_out.world_xz = particle.position_state.xz;
    result_out.field = particle.misc.zy;
    return result_out;
}


// BlueWater ocean/shaders/rain.wgsl, rain_rings: evaluate the signed slope
// of a Gaussian wave packet at a real collision instead of a synthetic grid.
// Distances are in quad radii. Map opposite slopes to shadow and glint.
float4 capillary_impact(SplashOut input, float radius, float pixel) {
    let wavelength = input.effect.y < 0.5 ? 0.18 : 0.25;
    let k = 2.0 * WEATHER_PI / wavelength;
    let width = wavelength * 0.7;
    let x = radius - 0.86 * input.age;
    let fade = 1.0 - input.age;
    let envelope = exp(-x * x / (width * width)) * fade * sqrt(fade);
    let slope = envelope * (cos(k * x) - 2.0 * x / (k * width * width) * sin(k * x));
    let directional = dot(input.local, float2(-0.6, 0.8)) / max(radius, 0.001);
    let resolved = 1.0 - smoothstep(0.25 * wavelength, 0.75 * wavelength, pixel);
    let alpha = abs(slope) * (0.26 + 0.66 * abs(directional)) * resolved;
    let tint = slope * directional > 0.0 ? 1.35 : 0.18;
    return float4(rain.color.rgb * tint, alpha * rain.appearance.z * rain.color.a * input.effect.z);
}

// Adapted from the supplied Shadertoy. The simulation supplies impact timing
// and the vertex stage supplies projection, so no camera-plane grid is needed.
float4 crown_impact(SplashOut input, float radius, float pixel) {
    let age = input.age;
    let p = input.local;
    let seed = input.effect.y;
    var light = 0.0;
    if (input.effect.x < 0.5) {
        let x = radius / 2.4 - age * 0.36;
        let env = exp(-abs(x) * 18.0) * smoothstep(0.0, 0.03, age) * pow(1.0 - age, 1.25);
        let wave = cos(x * 56.0) * env;
        // The impact plane is the flat reference, including on pitched roofs.
        // Project the signed radial gradient onto its tangent axes, then compare
        // the reflected sun and sky with and without the wave.
        let n = input.normal;
        let tangent = normalize(float3(n.y, -n.x, 0.0));
        let grad = p * (wave / (radius + 0.0001));
        let n_wave = normalize(n + 0.54 * (grad.x * tangent + grad.y * cross(tangent, n)));
        let ray = input.incident / max(length(input.incident), 0.0001);
        let flat_ray = reflect(ray, n);
        let wave_ray = reflect(ray, n_wave);
        let sun = rain.splash_light.xyz;
        let flat_spec = pow(saturate(dot(flat_ray, sun)), 24.0);
        let wave_spec = pow(saturate(dot(wave_ray, sun)), 24.0);
        let glint = 4.0 * abs(wave_spec - flat_spec) * rain.splash_light.w
            * smoothstep(0.0, 0.12, dot(n, sun));
        let sky = abs(wave_ray.y - flat_ray.y);
        let motion = abs(wave);
        light = (glint + 0.90 * sky + 0.55 * motion) * smoothstep(0.02, 0.15, motion)
            * (1.0 - smoothstep(0.09, 0.26, pixel));
        light += 1.4 * exp(-radius * radius * 360.0 - age * 26.0);
    } else if (input.effect.x < 1.5) {
        let t = age / 0.30;
        let sector = 2.0 * WEATHER_PI / 7.0;
        let angle = atan2(p.y, p.x) + seed * 2.0 * WEATHER_PI;
        let index = floor(angle / sector + 0.5);
        let h = frac(sin(fmod(index + 7.0, 7.0) * 41.3 + seed * 97.1) * 43758.5);
        let a = index * sector - seed * 2.0 * WEATHER_PI + (h - 0.5) * 0.25;
        let center = float2(cos(a), sin(a)) * ((0.035 + 0.20 * t) * (0.8 + 0.35 * h) * 3.0);
        let d = p - center;
        let width = max(0.060, pixel);
        light = exp(-dot(d, d) / (width * width)) * sin(t * WEATHER_PI)
            * 1.9 * (0.060 / width);
    } else {
        let t = (age - 0.10) / 0.34;
        light = exp(-radius * radius * 15.0) * sin(t * WEATHER_PI) * 2.15;
    }
    return float4(rain.color.rgb * 1.25, saturate(light * rain.appearance.z * rain.color.a) * input.effect.z);
}

[shader("fragment")]
float4 fs_splash(SplashOut input) : SV_Target0 {
    let radius = length(input.local);
    if (rain.look.w > 1.5) {
        let pixel = fwidth(radius);
        if (rain.look.w > 2.5) return crown_impact(input, radius, pixel);
        return capillary_impact(input, radius, pixel);
    }
    let ring_radius = lerp(0.16, 0.94, input.age);
    let ring = 1.0 - smoothstep(0.045, 0.12, abs(radius - ring_radius));

    // A faint six-lobed crown inside the expanding ring keeps impacts from
    // reading as perfectly clean water ripples on dry stone/metal surfaces.
    let angle = atan2(input.local.y, input.local.x);
    let lobe = pow(max(cos(angle * 6.0), 0.0), 10.0);
    let crown = lobe * smoothstep(0.12, 0.32, radius) * (1.0 - smoothstep(0.34, 0.72, radius));
    let fade = (1.0 - input.age) * (1.0 - input.age);

    // Reuse the existing impact particles as puddle ripples instead of adding a
    // second particle system. The impact carries the weather field's scores for
    // the surface it hit, and the shape is the very one the material pass draws,
    // so circular rings appear exactly where standing water is.
    let accumulation = clamp(rain.splash.w, 0.0, 1.0);
    var puddle = 0.0;
    if (accumulation > 0.001) {
        var field = weather_default_field();
        field.flat_area = input.field.x;
        field.basin = input.field.y;
        puddle = weather_puddle_shape(field, input.world_xz, accumulation, rain.look.x).coverage;
    }
    // The source wetness technique changes the surface normal/smoothness; it does
    // not paint bright white ripple decals over the scene. Keep only a restrained
    // impact flash here. The expanding water ring now lives in the puddle normal.
    let ring_gain = lerp(0.10, 0.16, puddle);
    let crown_gain = lerp(0.20, 0.08, puddle);
    let alpha = (ring * ring_gain + crown * crown_gain) * fade
        * rain.color.a * rain.appearance.z * lerp(1.05, 1.35, puddle) * input.effect.z;
    if (alpha < 0.004) {
        discard;
    }
    return float4(rain.color.rgb * lerp(1.01, 1.06, puddle), alpha);
}
