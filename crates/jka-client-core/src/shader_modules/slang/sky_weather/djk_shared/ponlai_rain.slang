// Adapted from Ponlai packages/render/weather/RainDrops.ts. See vendor/ponlai/LICENSE.
// Copyright (c) 2026 Hubery, Anderson Mancini and Sunag
// Copyright (c) 2010-2026 three.js authors
// SPDX-License-Identifier: MIT

// RainDrops.ts rainRadiance, in the client's display-relative light units.
float3 ponlaiRainLight(float3 view, float skyBias) {
    if (rain.look.x > 0.5) return rain.color.rgb;
    let sky = rain.color.rgb;
    let key = sky * rain.splash_light.w;
    let light = rain.splash_light.xyz;
    let ground = (sky + key * (max(light.y, 0.0) / WEATHER_PI)) * 0.14;
    let behind = lerp(ground, sky * 0.9, saturate(0.6 * view.y + 0.5 + skyBias));
    let forward = pow(max(dot(view, light), 0.0), 4.0) * (3.0 / (2.0 * WEATHER_PI));
    return behind + sky * 0.25 + key * forward;
}

float3 rainGridFaces(float3 uvw, float3 n) {
    let negative = select(n < 0.0, float3(0.5), float3(0.0));
    let squared = n * n;
    return light_volume.SampleLevel(light_sampler, uvw + float3(0.0, negative.x, 0.0), 0.0).rgb * squared.x
        + light_volume.SampleLevel(light_sampler, uvw + float3(0.0, negative.y, 1.0 / 3.0), 0.0).rgb * squared.y
        + light_volume.SampleLevel(light_sampler, uvw + float3(0.0, negative.z, 2.0 / 3.0), 0.0).rgb * squared.z;
}

// Not in RainDrops.ts: rain under a lamp takes the lamp's light and rain in the dark stays dark
// (r_rainLightGrid). Water scatters mostly forward, so light from behind the drop counts more.
float3 rainLight(float3 world, float3 view, float skyBias) {
    let open = ponlaiRainLight(view, skyBias);
    if (rain.look.x > 0.5 || rain.grid.x < 0.5) return open;
    let p = world.x * light_volume_info.from_world[0].xyz + world.y * light_volume_info.from_world[1].xyz
        + world.z * light_volume_info.from_world[2].xyz + light_volume_info.from_world[3].xyz;
    if (any(abs(p) > 0.5)) return open;
    uint width, height, depth;
    light_cells.GetDimensions(width, height, depth);
    let cells = float3(width, height, depth);
    let uvw = clamp((p + 0.5) * cells, 0.5, cells - 0.5) / cells;
    // Cells inside walls are black: divide by the lit part.
    let lit = light_cells.SampleLevel(light_sampler, uvw, 0.0).a;
    let atlas = uvw / float3(1.0, 2.0, 3.0);
    var light = (rainGridFaces(atlas, view) * 0.65 + rainGridFaces(atlas, -view) * 0.35)
        * (light_volume_info.falloff_intensity.w / max(lit, 0.1));
    if (rain.grid.z > 0.5) light *= light;
    // The weather light on the world around the drop (weather_light_tint); drops fall in the open, so all of it.
    let packed = uint(rain.grid.w);
    if (packed != 0u) {
        let hue = float3(packed & 255u, (packed >> 8u) & 255u, (packed >> 16u) & 255u);
        let luminance = float3(0.2126, 0.7152, 0.0722);
        light = hue * (dot(light, luminance) / max(dot(hue, luminance), 1.0));
    }
    let tint = rain.color.rgb / max(max(rain.color.r, rain.color.g), max(rain.color.b, 0.001));
    return lerp(open, light * tint * rain.grid.y + open * 0.06, smoothstep(0.02, 0.2, lit));
}

DropOut ponlaiStreak(RainParticle drop, uint vertex) {
    DropOut result;
    let head = drop.position_state.xyz;
    let velocity = drop.velocity_age.xyz;
    let speed = max(length(velocity), 0.001);
    let axis = velocity / speed;
    let toEye = camera.camera_pos_time.xyz - head;
    let distance = max(length(toEye), 0.001);
    let side = normalize(cross(axis, toEye) + float3(1e-6, 0.0, 0.0));
    let diameter = 0.003 * rain.ponlai.z;
    let width = max(diameter, distance * rain.ponlai.y * 1.3);
    let streak = speed * 0.032 * (0.75 + drop.misc.y * 0.5) + width;
    result.across = vertex < 2u ? -1.0 : 1.0;
    result.along = float(vertex & 1u);
    let p = head + axis * ((result.along - 1.0) * streak) + side * (0.5 * result.across * width);
    result.position = mul(camera.view_proj, float4(p, 1.0));
    let glint = 0.35 + 1.3 * drop.misc.z * drop.misc.z;
    result.opacity = drop.velocity_age.w * pow(diameter / width, 0.6) * glint * (0.5 + 0.6 * rain.ponlai.x);
    result.radiance = rainLight(head, -toEye / distance, 0.0);
    result.veil_light = float3(0.0);
    return result;
}

float ponlaiSpray(float2 p, float t, float tilt, float seed, float pixels) {
    let q = (p - float2(0.0, 0.07)) / float2(0.08, 0.14);
    let glint = exp(-dot(q, q)) * pow(1.0 - t, 1.5);
    if (pixels <= 12.0) return glint;
    let c = sqrt(saturate(1.0 - tilt * tilt));
    let radius = sqrt(t) * 0.2 + 0.05;
    let height = sin(min(t * 1.4, 1.0) * WEATHER_PI) * 0.1;
    let around = clamp(p.x / radius, -1.0, 1.0);
    let depth = sqrt(saturate(1.0 - around * around)) * radius * tilt;
    let inside = 1.0 - smoothstep(radius * 0.85, radius, abs(p.x));
    let points = sin(around * 7.0 + seed * 6.28) * 0.5 + 0.5;
    let rim = (p.y - height * c + float2(depth, -depth)) * 100.0;
    let edges = exp(-rim * rim) * float2(0.5, 0.25);
    let crown = max(edges.x, edges.y) * (0.3 + 0.7 * points * points) * inside * smoothstep(0.005, 0.03, height);
    float droplets = 0.0;
    [unroll] for (int k = 0; k < 7; ++k) {
        let h1 = frac(seed * (13.37 + float(k) * 7.13) + float(k) * 0.618);
        let h2 = frac(seed * (29.71 + float(k) * 3.31) + float(k) * 0.271);
        let angle = (h1 + float(k) / 7.0) * 2.0 * WEATHER_PI;
        let travel = (h2 * 0.25 + 0.2) * t;
        let rise = (h2 * 0.5 + 0.45) * t - t * t * 0.85;
        let at = float2(travel * cos(angle), -travel * sin(angle) * tilt + max(rise, 0.0) * c);
        let d = (p - at) / (0.022 * (1.0 - t * 0.4));
        droplets += exp(-dot(d, d)) * smoothstep(-0.02, 0.01, rise);
    }
    let spark = exp(-dot(p, p) / 0.0009) * (1.0 - smoothstep(0.0, 0.3, t));
    let shape = min(1.5, crown + droplets + spark) * pow(1.0 - t, 1.2);
    return lerp(glint, shape, smoothstep(12.0, 40.0, pixels));
}

SplashOut ponlaiImpact(RainParticle drop, float2 corner) {
    SplashOut result = (SplashOut)0;
    result.position = float4(2.5, 2.5, 0.0, 1.0);
    let water = drop.misc.w >= 2.0;
    let t = drop.velocity_age.w / (water ? 0.16 : 0.26);
    if (rain.look.y > 0.5 || t >= 1.0) return result;
    let base = drop.position_state.xyz;
    let eye = camera.camera_pos_time.xyz - base;
    let distance = max(length(eye), 0.001);
    let view = eye / distance;
    let tilt = clamp(view.y, 0.05, 1.0);
    let right = normalize(cross(float3(0.0, 1.0, 0.0), view) + float3(1e-6, 0.0, 0.0));
    let up = cross(view, right);
    let size = rain.ponlai.z * 0.18 * (water ? 0.55 : 1.0)
        * (drop.misc.y * 0.6 + 0.7) * (rain.ponlai.x * 0.4 + 0.7);
    let pixel = max(distance * rain.ponlai.y, 0.0001);
    let drawn = max(size, pixel * 7.0);
    let origin = tilt * 0.38 - 0.42;
    let p = 0.5 * corner - float2(0.0, origin);
    let offset = (right * p.x + up * p.y) * drawn + float3(0.0, 0.5, 0.0);
    result.position = mul(camera.view_proj, float4(base + offset, 1.0));
    result.age = t;
    result.local = p;
    result.field = float2(tilt, drawn / pixel);
    result.effect = float2(drop.misc.z, (size / drawn) * (size / drawn));
    result.incident = rainLight(base + float3(0.0, 8.0, 0.0), -view, 0.6);
    return result;
}

float4 ponlaiSplash(SplashOut input) {
    let t = saturate(input.age);
    let shape = ponlaiSpray(input.local, t, input.field.x, input.effect.x, input.field.y);
    return float4(input.incident * 1.3, saturate(shape * input.effect.y));
}

// Rain.ts veilCoverage. The client has a depth-tested rain pass, so draw the
// three spheres there. Opaque surfaces clip the rain at each shell's radius.
DropOut ponlaiVeilVertex(uint vertex, uint instance) {
    let shell = instance / 384u;
    let face = (instance / 64u) % 6u;
    let tile = uint2(instance % 8u, (instance / 8u) % 8u);
    let uv = float2(tile + uint2(vertex >> 1u, vertex & 1u)) * 0.25 - 1.0;
    let signFace = (face & 1u) == 0u ? 1.0 : -1.0;
    let dir = normalize(face < 2u ? float3(signFace, uv) :
        (face < 4u ? float3(uv.x, signFace, uv.y) : float3(uv, signFace)));
    let radius = shell == 0u ? 48.0 : (shell == 1u ? 80.0 : 130.0);
    let world = camera.camera_pos_time.xyz + dir * (radius * rain.ponlai.z);
    DropOut result;
    result.position = rain.look.y > 0.5 ? float4(2.5, 2.5, 0.0, 1.0)
        : mul(camera.view_proj, float4(world, 1.0));
    result.across = radius;
    result.along = float(shell);
    result.opacity = -1.0;
    result.radiance = dir;
    result.veil_light = rain.grid.x > 0.5 ? rainLight(world, dir, 0.0) : float3(0.0);
    return result;
}

float ponlaiRainHash(float2 p) {
    return frac(sin(dot(p, float2(71.73, 139.91))) * 19687.317);
}

float4 ponlaiVeil(DropOut input) {
    let direction = normalize(input.radiance);
    let source = rain.veil.xyz;
    let side = normalize(cross(source, float3(0.0, 0.0, 1.0)));
    let other = cross(source, side);
    let polar = acos(clamp(dot(direction, source), -1.0, 1.0));
    let azimuth = atan2(dot(direction, other), dot(direction, side)) / (2.0 * WEATHER_PI) + 0.5;
    let away = smoothstep(0.12, 0.45, abs(sin(polar)));
    let radius = round(input.across);
    let shell = round(input.along);
    let columns = round(2.0 * WEATHER_PI * radius / 0.22);
    let column = azimuth * columns;
    let cell = floor(column);
    let seed = float2(cell, shell * 17.13);
    let fall = polar * radius - rain.veil.w * (8.7 * (0.9 + 0.04 * shell)) - ponlaiRainHash(seed) * 37.0;
    let row = floor(fall / 1.04);
    let along = frac(fall / 1.04) * 2.6;
    let present = ponlaiRainHash(float2(cell + row * 0.618, row + shell * 3.7)) < rain.ponlai.x * 0.8;
    if (!present || along >= 1.0 || away <= 0.0) return float4(0.0);
    let centre = ponlaiRainHash(seed + row) * 0.6 + 0.2;
    let drop = 0.0016 / radius;
    let halfWidth = max(drop, rain.ponlai.y * 0.5);
    let across = abs(frac(column) - centre) * (2.0 * WEATHER_PI / columns) * sin(polar);
    let profile = (1.0 - smoothstep(halfWidth * 0.4, halfWidth, across)) * (drop / halfWidth);
    let g = ponlaiRainHash(seed + row * 1.31 + 5.1);
    let streak = smoothstep(0.0, 0.15, along) * (1.0 - smoothstep(0.6, 1.0, along)) * (g * g * 1.6 + 0.25);
    let opacity = profile * streak * away * (rain.ponlai.x * 0.5 + 0.5);
    let light = rain.grid.x > 0.5 ? input.veil_light : ponlaiRainLight(direction, 0.0);
    return float4(light, saturate(opacity));
}
