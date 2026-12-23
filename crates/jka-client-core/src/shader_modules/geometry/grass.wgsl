// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section GrassGlobals
struct GrassGlobals {
    sun_direction_strength: vec4<f32>,
    sun_color: vec4<f32>,
    base_color: vec4<f32>,
    tip_color: vec4<f32>,
    sss_color: vec4<f32>,
    params: vec4<f32>,
    weather_wind: vec4<f32>,
    relight: vec4<f32>,
    // Self-applied Legacy fog: linear RGB, depthForOpaque.
    legacy_fog_color_depth: vec4<f32>,
    // x: 0 off, 1 authored global EXP2, 2 manual; y: self-fog scale;
    // z: local brush-fog authored scale.
    legacy_fog_params: vec4<f32>,
    // Slot 0 is none. Slots 1..255 mirror local BSP fogs used by grass roots.
    local_fog_color_depth: array<vec4<f32>, 256>,
    interaction_info: vec4<f32>,
    impulse_positions: array<vec4<f32>, 64>,
    impulse_directions: array<vec4<f32>, 64>,
    impulse_params: array<vec4<f32>, 64>,
    impulse_cells: array<vec4<u32>, 512>,
    burn_params: vec4<f32>,
};
// @djk-endsection

// @djk-section rotate_y
fn rotate_y(v: vec3<f32>, angle: f32) -> vec3<f32> {
    let s = sin(angle);
    let c = cos(angle);
    return vec3<f32>(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}
// @djk-endsection

// @djk-section ease_in_quartic
fn ease_in_quartic(x: f32) -> f32 {
    let a = x * x;
    return a * a;
}
// @djk-endsection

// @djk-section grass_legacy_srgb_channel_to_linear
fn grass_legacy_srgb_channel_to_linear(value: f32) -> f32 {
    let c = clamp(value, 0.0, 1.0);
    return select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}

fn grass_legacy_authored_fog_color(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        grass_legacy_srgb_channel_to_linear(color.r),
        grass_legacy_srgb_channel_to_linear(color.g),
        grass_legacy_srgb_channel_to_linear(color.b)
    );
}

// Legacy fog: procedural grass is not a BSP material stage, so it fogs itself
// with the same curves as bsp.wgsl legacy_fog_color_amount (see
// FogSystem::legacy_self_fog). Authored global fog (both Legacy modes) is instead
// applied by the in-scene fullscreen pass using the ground depth behind it.
fn apply_grass_legacy_fog(rgb: vec3<f32>, world_position: vec3<f32>, fog_slot: u32) -> vec3<f32> {
    if (!ENABLE_LEGACY_FOG) {
        return rgb;
    }
    if (fog_slot != 0u) {
        let local_fog = grass.local_fog_color_depth[min(fog_slot, 255u)];
        if (local_fog.a > 0.0) {
            let radial = distance(world_position, camera.camera_pos_time.xyz)
                / max(local_fog.a, 0.001);
            let amount = clamp(radial * grass.legacy_fog_params.z, 0.0, 1.0);
            return mix(rgb, grass_legacy_authored_fog_color(local_fog.rgb), amount);
        }
    }
    let mode = grass.legacy_fog_params.x;
    if (mode < 0.5) {
        return rgb;
    }
    let authored_depth = max(grass.legacy_fog_color_depth.a, 0.001);
    let scale = grass.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
        let forward_distance = max(
            dot(world_position - camera.camera_pos_time.xyz, normalize(camera.camera_forward.xyz)),
            0.0
        );
        let scaled = forward_distance / authored_depth * scale;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        let radial = distance(world_position, camera.camera_pos_time.xyz) / authored_depth;
        amount = 1.0 - exp(-radial * scale * 0.26);
    }
    return mix(rgb, grass.legacy_fog_color_depth.rgb, clamp(amount, 0.0, 1.0));
}
// @djk-endsection

// @djk-section PreparedWords
struct PreparedWords { words: array<u32>, };
// @djk-endsection

// @djk-section VertexInput
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @builtin(instance_index) instance_index: u32,
};
// @djk-endsection

// @djk-section grass_contact
const grassImpulseControl: vec4<f32> = vec4<f32>(1.0, 0.6, 32.0, 4.0);
const grassImpulseAfterWindParams: vec2<f32> = vec2<f32>(1.5, 6.0);
fn grassAfterImpulseWind(envelope: f32, edgefade: f32, intensity: f32, phase: f32, random: f32) -> vec2<f32>
{
    if(envelope <= 0.0 || grassImpulseControl.w <= 0.0) { return vec2<f32>(0.0); }
    var chaosdir = vec2<f32>(sin(phase*1.13 + random*11.7),
    sin(phase*0.79 + random*19.3 + 2.4));
    var forcevariation = 0.68 + 0.32*sin(phase*0.61 + random*13.7 + 4.1);
    return chaosdir/max(length(chaosdir), 0.001)*
    (grassImpulseControl.x*grassImpulseControl.w*intensity*0.436332313*edgefade*envelope*forcevariation);
}

fn grassImpulseSpring(age: f32, risetime: f32, holdtime: f32, recoverytime: f32, variation: f32) -> f32
{
    if(age <= 0.0) { return 0.0; }
    var attack = smoothstep(0.0, risetime, age);
    if(age <= risetime + holdtime) { return attack; }
    var progress = clamp((age - risetime - holdtime)/max(recoverytime, 0.001), 0.0, 1.0);
    var decay = (1.0 - progress)*(1.0 - progress);
    var spring = sin(progress*3.141592654*mix(2.2, 3.8, variation))*(1.0 - progress)*0.24;
    return decay + spring;
}

fn grass_contact(root: vec3<f32>, random: f32) -> vec3<f32> {
    let count = u32(grass.interaction_info.y);
    if (count == 0u) { return vec3<f32>(0.0, 0.0, 1.0); }
    var bend = vec2<f32>(0.0);
    let cell = bitcast<vec2<u32>>(vec2<i32>(floor(root.xz / 256.0)));
    var slot = ((cell.x * 0x9e3779b1u) ^ (cell.y * 0x85ebca6bu)) & 511u;
    var masks = vec2<u32>(0u);
    for (var probe = 0u; probe < 512u; probe++) {
        let entry = grass.impulse_cells[slot];
        if ((entry.z | entry.w) == 0u) { break; }
        if (all(entry.xy == cell)) { masks = entry.zw; break; }
        slot = (slot + 1u) & 511u;
    }
    for (var word = 0u; word < 2u; word++) {
        var mask = masks[word];
        while (mask != 0u) {
            let i = word * 32u + firstTrailingBit(mask);
            mask = mask & (mask - 1u);
            let impulse = grass.impulse_positions[i];
            let d = grass.impulse_directions[i];
            let params = grass.impulse_params[i];
            var offset = (root - impulse.xyz) / (36.0 / 7.0);
            var distancefromimpulse = length(offset.xz);
            var radius_source = impulse.w / (36.0 / 7.0);
            var vertical = select(impulse.w, 30.0, params.x > 1.5);
            if (abs(root.y - impulse.y) >= vertical) { continue; }
            if (distancefromimpulse >= radius_source) { continue; }

            var radialdir = offset.xz/max(length(offset.xz), 0.001);
            var radius = radius_source;
            var intensity = clamp(d.w, 0.0, 1.0);
            var response: f32 = 0.0;
            var normalizeddistance = clamp(distancefromimpulse/radius, 0.0, 1.0);
            var spatialphase = random*17.0 + distancefromimpulse*0.37 +
            dot((impulse.xz / (36.0 / 7.0)), vec2<f32>(0.071, 0.113));
            var wobblephase = params.y*grassImpulseControl.z + spatialphase;
            var wobble = sin(wobblephase);
            var wobbleamount = grassImpulseControl.y;
            if(params.x < 0.5)
            {
                var corelifetime = max(params.w - grassImpulseAfterWindParams.x, 0.001);
                var variation = fract(random*7.31 + spatialphase*0.17);
                var variation2 = fract(random*13.17 + spatialphase*0.11);
                var risetime = mix(0.035, 0.075, variation);
                var holdtime = mix(0.05, 0.12, variation2);
                var primarytime = corelifetime + min(grassImpulseAfterWindParams.x*0.18, 0.25);
                var recoverytime = max(primarytime - risetime - holdtime, 0.12)*mix(0.76, 1.0, variation2);
                response = grassImpulseSpring(params.y, risetime, holdtime, recoverytime, variation);
                var edgefade = 1.0 - smoothstep(0.0, 1.0, normalizeddistance);
                var recoveryprogress = clamp((params.y - risetime - holdtime)/max(recoverytime, 0.001), 0.0, 1.0);
                var wobblefade = edgefade*smoothstep(0.0, risetime, params.y)*(1.0 - recoveryprogress);
                var afterage = params.y;
                var afterduration = max(grassImpulseAfterWindParams.x, 0.001);
                var afterwind = smoothstep(0.0, min(0.10, afterduration*0.15), afterage)*
                (1.0 - smoothstep(afterduration*0.40, afterduration, afterage));
                var shotdir = d.xy/max(length(d.xy), 0.001);
                var rejectdir = radialdir - shotdir*params.z;
                var bladevariation = random*2.0 - 1.0;
                rejectdir += vec2<f32>(-rejectdir.y, rejectdir.x)*(0.18*bladevariation + 0.55*wobbleamount*wobble*wobblefade);
                var bendresponse = response + 0.16*wobbleamount*wobble*wobblefade;
                bend += rejectdir/max(length(rejectdir), 0.001)*
                (grassImpulseControl.x*intensity*1.396263402*edgefade*bendresponse);
                var afterphase = afterage*grassImpulseAfterWindParams.y + spatialphase;
                bend += grassAfterImpulseWind(afterwind, edgefade, intensity, afterphase, random);
            }
            else if(params.x < 1.5)
            {
                var speed = max(params.z, 0.001);
                var arrivaltime = distancefromimpulse/speed;
                var timesinceimpact = params.y - arrivaltime;
                var corelifetime = max(params.w - grassImpulseAfterWindParams.x, 0.001);
                var remainingtime = max(corelifetime - arrivaltime, 0.001);
                var variation = fract(random*7.31 + spatialphase*0.17);
                var variation2 = fract(random*13.17 + spatialphase*0.11);
                var risetime = mix(0.05, 0.13, variation);
                var holdtime = min(mix(0.12, 0.28, intensity)*mix(0.75, 1.25, variation2), remainingtime*0.30);
                var primarytime = remainingtime + min(grassImpulseAfterWindParams.x*0.35, 0.55);
                var recoverytime = max(primarytime - risetime - holdtime, 0.16)*mix(0.78, 1.0, variation2);
                var recoveryprogress = clamp((timesinceimpact - risetime - holdtime)/max(recoverytime, 0.001), 0.0, 1.0);
                var returnphase = max(timesinceimpact - risetime - holdtime, 0.0)*grassImpulseAfterWindParams.y + spatialphase;
                var returnwobble = sin(returnphase) + 0.35*sin(returnphase*1.73 + random*8.3);
                if (timesinceimpact < 0.0) { response = 0.0; }
                else { response = grassImpulseSpring(timesinceimpact, risetime, holdtime, recoverytime, variation); }
                var afterwindedgefade = max(1.0 - normalizeddistance, 0.0);
                var impulseedgefade = afterwindedgefade*(1.0 + 1.25*normalizeddistance);
                var recoverychaos = (1.0 - recoveryprogress)*step(risetime + holdtime, timesinceimpact);
                var wakewobble = afterwindedgefade*step(0.0, timesinceimpact)*response*wobbleamount*
                mix(0.30*wobble, returnwobble, recoverychaos);
                var afterage = max(timesinceimpact, 0.0);
                var afterduration = max(grassImpulseAfterWindParams.x, 0.001);
                var afterwind = smoothstep(0.0, min(0.10, afterduration*0.15), afterage)*
                (1.0 - smoothstep(afterduration*0.40, afterduration, afterage));
                var explosiondir = radialdir + vec2<f32>(-radialdir.y, radialdir.x)*(0.70*wakewobble);
                var bendresponse = response*(1.0 + 0.18*wobbleamount*returnwobble*recoverychaos);
                bend += explosiondir/max(length(explosiondir), 0.001)*
                (grassImpulseControl.x*intensity*1.483529864*impulseedgefade*bendresponse);
                var afterphase = afterage*grassImpulseAfterWindParams.y + spatialphase;
                bend += grassAfterImpulseWind(afterwind, afterwindedgefade, intensity, afterphase, random);
            }
            else
            {
                var variation = fract(random*11.73 + spatialphase*0.19);
                var contactage = params.y;
                var releaseage = d.z;
                var recoverytime = max(params.w, 0.001);
                var recoveryprogress = clamp(releaseage/recoverytime, 0.0, 1.0);
                var recovery = (1.0 - recoveryprogress)*(1.0 - recoveryprogress) +
                sin(recoveryprogress*3.141592654*mix(2.0, 3.0, variation))*(1.0 - recoveryprogress)*0.10;
                response = smoothstep(0.0, mix(0.045, 0.085, variation), contactage)*recovery;
                var edgefade = 1.0 - smoothstep(0.45, 1.0, normalizeddistance);
                var fallbackdir = vec2<f32>(cos(spatialphase), sin(spatialphase));
                var playerdir = d.xy;
                var flatteningdir = select(fallbackdir, radialdir, distancefromimpulse > 0.05);
                if(length(playerdir) > 0.001) {
                    flatteningdir = normalize(flatteningdir + normalize(playerdir)*mix(0.12, 0.28, normalizeddistance));
                }
                bend += flatteningdir*(grassImpulseControl.x*intensity*1.483529864*edgefade*response);
            }
        }
    }
    let magnitude = length(bend);
    // XY retains the actual upstream angular vector for the tuft arc. Godot
    // consumes its direction and the normalized remaining upright factor.
    return vec3<f32>(bend, 1.0 - clamp(magnitude / 1.483529864, 0.0, 1.0));
}


// grassWorldVertex wind terms from glsl/grass.cfg. Existing JKA weather supplies
// direction and strength; the existing repeating noise texture replaces tex4.
fn tuft_wind(root: vec3<f32>, random: f32, time: f32, world_angle: f32, weather_speed: f32) -> vec2<f32> {
    let source_xy = root.xz / (36.0 / 7.0);
    let winddir = vec2<f32>(cos(world_angle), sin(world_angle));
    let scroll = -winddir * (time * 0.1);
    let gustnoise = textureSampleLevel(wind_noise, noise_sampler, source_xy * 0.05 + scroll, 0.0).r * 2.0 - 1.0;
    let detailnoise = textureSampleLevel(wind_noise, noise_sampler, source_xy * 0.25 + scroll * 1.371 + vec2<f32>(0.413, 0.719), 0.0).r * 2.0 - 1.0;
    let localstrength = max(0.0, 1.0 + gustnoise * 0.55 + detailnoise * 0.2);
    let localdir = normalize(winddir + vec2<f32>(-winddir.y, winddir.x) * (detailnoise * 0.2));
    let phase = 6.283185307 * (fract(time / 3.0) + random + dot(source_xy, vec2<f32>(0.015, 0.015 * 1.371)));
    return localdir * (sin(phase) * (0.2 * weather_speed / 0.375) * localstrength);
}
// @djk-endsection

// @djk-section tuft_transform
// grass.cpp textureload(slot.grass, 2): T is clamped, S repeats. The shared
// sampler repeats (wind noise needs it), so clamp V to the edge texel centres.
fn tuft_sprite_uv(uv: vec2<f32>, size: vec2<u32>) -> vec2<f32> {
    let half_texel = 0.5 / f32(max(size.y, 1u));
    return vec2<f32>(uv.x, clamp(uv.y, half_texel, 1.0 - half_texel));
}
fn tuft_offset(card: vec3<f32>, height: f32, width_ratio: f32, random: f32,
               yaw_random: f32, camera_distance_m: f32, impulse_bend: vec2<f32>, wind: vec2<f32>) -> vec3<f32> {
    let scale = mix(0.8, 1.2, random);
    let distance_source = camera_distance_m / ((36.0 / 7.0) * grass.params.x);
    let taper = clamp((768.0 - distance_source) / (768.0 * 0.3), 0.0, 1.0);
    let bladeheight = height * scale * taper;
    let yaw = yaw_random * 6.283185307;
    let sn = sin(yaw);
    let cs = cos(yaw);
    let lateral = vec3<f32>(cs*card.x - sn*card.z, 0.0, sn*card.x + cs*card.z) * height * width_ratio * scale * 0.5;
    let wind_offset = wind * bladeheight * card.y * card.y;
    var result = lateral + vec3<f32>(wind_offset.x, bladeheight * card.y - 0.197 * height, wind_offset.y);
    let bendangle = min(length(impulse_bend), 1.483529864);
    if (bendangle > 0.0001 && card.y > 0.0) {
        let benddir = impulse_bend / bendangle;
        let arcangle = bendangle * card.y;
        let arcradius = bladeheight / bendangle;
        let horizontaloffset = benddir * (arcradius * (1.0 - cos(arcangle)));
        let bentheight = arcradius * sin(arcangle);
        result += vec3<f32>(horizontaloffset.x, bentheight - bladeheight * card.y, horizontaloffset.y);
    }
    return result;
}
// @djk-endsection

// @djk-section grass_burn
fn grass_burn_delta(now: u32, start_tick: u32) -> f32 {
    let dt = (now + 65536u - start_tick) & 65535u;
    return f32(i32(dt) - select(0, 65536, dt >= 32768u)) * 16.0;
}
fn grass_burn_sample(cell: vec2<i32>, now: u32) -> vec2<f32> {
    let state = textureLoad(grass_burn_field, cell, 0).xy;
    if ((state.y & 65535u) == 0u) { return vec2<f32>(0.0); }
    let age = grass_burn_delta(now, state.x & 65535u);
    let recovery_age = grass_burn_delta(now, state.x >> 16u);
    if (age < 0.0 || recovery_age > 15016.0) { return vec2<f32>(0.0); }
    let ignition = clamp(age / 150.0, 0.0, 1.0);
    let glowphase = clamp(age / 500.0, 0.0, 1.0);
    let recovery = clamp(recovery_age / 15000.0, 0.0, 1.0);
    let strength = (1.0 - recovery) * ignition * (f32(state.y) / 65535.0);
    return vec2<f32>(strength, strength * (1.0 - abs(2.0 * glowphase - 1.0)));
}
fn grass_burn_state(root: vec3<f32>) -> vec2<f32> {
    if (!ENABLE_GRASS_BURN || grass.interaction_info.w < 0.5) { return vec2<f32>(0.0); }
    let fieldcoord = (root.xz - grass.burn_params.xy) / grass.burn_params.z - vec2<f32>(0.5);
    let size = vec2<i32>(textureDimensions(grass_burn_field));
    if (any(fieldcoord < vec2<f32>(-0.5)) || any(fieldcoord >= vec2<f32>(size) - vec2<f32>(0.5))) { return vec2<f32>(0.0); }
    let base = vec2<i32>(floor(fieldcoord));
    let blend = fract(fieldcoord);
    // The window follows the player; its cells wrap (grass/burn.rs).
    let at = base + vec2<i32>(round(grass.burn_params.xy / grass.burn_params.z));
    let wrap = size - vec2<i32>(1);
    let now = u32(grass.burn_params.w);
    let a = grass_burn_sample(at & wrap, now);
    let b = grass_burn_sample((at + vec2<i32>(1,0)) & wrap, now);
    let c = grass_burn_sample((at + vec2<i32>(0,1)) & wrap, now);
    let d = grass_burn_sample((at + vec2<i32>(1)) & wrap, now);
    return mix(mix(a,b,blend.x), mix(c,d,blend.x), blend.y);
}
fn grass_char_albedo(albedo: vec3<f32>, burn: vec2<f32>) -> vec3<f32> {
    if (!ENABLE_GRASS_BURN) { return albedo; }
    // Upstream multiplies the material, rather than lerping to a flat char color.
    return albedo * mix(vec3<f32>(1.0), vec3<f32>(0.0685, 0.03955, 0.03955), burn.x);
}
fn grass_burn_emission(burn: vec2<f32>, height: f32, random: f32) -> vec3<f32> {
    if (!ENABLE_GRASS_BURN) { return vec3<f32>(0.0); }
    // The source's animated burn mask texture is not in the GLSL archive.
    return vec3<f32>(1.0, 0.0242, 0.0) * (burn.y * 6.0) * mix(0.4, 1.0, random) * height;
}
// @djk-endsection
