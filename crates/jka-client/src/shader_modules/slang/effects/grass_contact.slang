// Phase 5: equations ported from supplied glsl/grass.cfg; host ABI retained.
static const float4 grassImpulseControl = float4(1.0, 0.6, 32.0, 4.0);
static const float2 grassImpulseAfterWindParams = float2(1.5, 6.0);
float2 grassAfterImpulseWind(float envelope, float edgefade, float intensity, float phase, float random) {
    if(envelope <= 0.0 || grassImpulseControl.w <= 0.0) { return float2(0.0); }
    var chaosdir = float2(sin(phase*1.13 + random*11.7),
    sin(phase*0.79 + random*19.3 + 2.4));
    var forcevariation = 0.68 + 0.32*sin(phase*0.61 + random*13.7 + 4.1);
    return chaosdir/max(length(chaosdir), 0.001)*
    (grassImpulseControl.x*grassImpulseControl.w*intensity*0.436332313*edgefade*envelope*forcevariation);
}

float grassImpulseSpring(float age, float risetime, float holdtime, float recoverytime, float variation) {
    if(age <= 0.0) { return 0.0; }
    var attack = smoothstep(0.0, risetime, age);
    if(age <= risetime + holdtime) { return attack; }
    var progress = clamp((age - risetime - holdtime)/max(recoverytime, 0.001), 0.0, 1.0);
    var decay = (1.0 - progress)*(1.0 - progress);
    var spring = sin(progress*3.141592654*lerp(2.2, 3.8, variation))*(1.0 - progress)*0.24;
    return decay + spring;
}

float3 grass_contact(float3 root, float random) {
    let count = uint(grass.interaction_info.y);
    if (count == 0u) { return float3(0.0, 0.0, 1.0); }
    var bend = float2(0.0);
    let cell = asuint(int2(floor(root.xz / 256.0)));
    var slot = ((cell.x * 0x9e3779b1u) ^ (cell.y * 0x85ebca6bu)) & 511u;
    var masks = uint2(0u);
    for (var probe = 0u; probe < 512u; probe++) {
        let entry = grass.impulse_cells[slot];
        if ((entry.z | entry.w) == 0u) { break; }
        if (all(entry.xy == cell)) { masks = entry.zw; break; }
        slot = (slot + 1u) & 511u;
    }
    for (var word = 0u; word < 2u; word++) {
        var mask = masks[word];
        while (mask != 0u) {
            let i = word * 32u + uint(firstbitlow(mask));
            mask = mask & (mask - 1u);
            let impulse = grass.impulse_positions[i];
            let d = grass.impulse_directions[i];
            let params = grass.impulse_params[i];
            var offset = (root - impulse.xyz) / (36.0 / 7.0);
            var distancefromimpulse = length(offset.xz);
            var radius_source = impulse.w / (36.0 / 7.0);
            var vertical = djk_select(impulse.w, 30.0, params.x > 1.5);
            if (abs(root.y - impulse.y) >= vertical) { continue; }
            if (distancefromimpulse >= radius_source) { continue; }

            var radialdir = offset.xz/max(length(offset.xz), 0.001);
            var radius = radius_source;
            var intensity = clamp(d.w, 0.0, 1.0);
            float response = 0.0;
            var normalizeddistance = clamp(distancefromimpulse/radius, 0.0, 1.0);
            var spatialphase = random*17.0 + distancefromimpulse*0.37 +
            dot((impulse.xz / (36.0 / 7.0)), float2(0.071, 0.113));
            var wobblephase = params.y*grassImpulseControl.z + spatialphase;
            var wobble = sin(wobblephase);
            var wobbleamount = grassImpulseControl.y;
            if(params.x < 0.5)
            {
                var corelifetime = max(params.w - grassImpulseAfterWindParams.x, 0.001);
                var variation = frac(random*7.31 + spatialphase*0.17);
                var variation2 = frac(random*13.17 + spatialphase*0.11);
                var risetime = lerp(0.035, 0.075, variation);
                var holdtime = lerp(0.05, 0.12, variation2);
                var primarytime = corelifetime + min(grassImpulseAfterWindParams.x*0.18, 0.25);
                var recoverytime = max(primarytime - risetime - holdtime, 0.12)*lerp(0.76, 1.0, variation2);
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
                rejectdir += float2(-rejectdir.y, rejectdir.x)*(0.18*bladevariation + 0.55*wobbleamount*wobble*wobblefade);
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
                var variation = frac(random*7.31 + spatialphase*0.17);
                var variation2 = frac(random*13.17 + spatialphase*0.11);
                var risetime = lerp(0.05, 0.13, variation);
                var holdtime = min(lerp(0.12, 0.28, intensity)*lerp(0.75, 1.25, variation2), remainingtime*0.30);
                var primarytime = remainingtime + min(grassImpulseAfterWindParams.x*0.35, 0.55);
                var recoverytime = max(primarytime - risetime - holdtime, 0.16)*lerp(0.78, 1.0, variation2);
                var recoveryprogress = clamp((timesinceimpact - risetime - holdtime)/max(recoverytime, 0.001), 0.0, 1.0);
                var returnphase = max(timesinceimpact - risetime - holdtime, 0.0)*grassImpulseAfterWindParams.y + spatialphase;
                var returnwobble = sin(returnphase) + 0.35*sin(returnphase*1.73 + random*8.3);
                if (timesinceimpact < 0.0) { response = 0.0; }
                else { response = grassImpulseSpring(timesinceimpact, risetime, holdtime, recoverytime, variation); }
                var afterwindedgefade = max(1.0 - normalizeddistance, 0.0);
                var impulseedgefade = afterwindedgefade*(1.0 + 1.25*normalizeddistance);
                var recoverychaos = (1.0 - recoveryprogress)*step(risetime + holdtime, timesinceimpact);
                var wakewobble = afterwindedgefade*step(0.0, timesinceimpact)*response*wobbleamount*
                lerp(0.30*wobble, returnwobble, recoverychaos);
                var afterage = max(timesinceimpact, 0.0);
                var afterduration = max(grassImpulseAfterWindParams.x, 0.001);
                var afterwind = smoothstep(0.0, min(0.10, afterduration*0.15), afterage)*
                (1.0 - smoothstep(afterduration*0.40, afterduration, afterage));
                var explosiondir = radialdir + float2(-radialdir.y, radialdir.x)*(0.70*wakewobble);
                var bendresponse = response*(1.0 + 0.18*wobbleamount*returnwobble*recoverychaos);
                bend += explosiondir/max(length(explosiondir), 0.001)*
                (grassImpulseControl.x*intensity*1.483529864*impulseedgefade*bendresponse);
                var afterphase = afterage*grassImpulseAfterWindParams.y + spatialphase;
                bend += grassAfterImpulseWind(afterwind, afterwindedgefade, intensity, afterphase, random);
            }
            else
            {
                var variation = frac(random*11.73 + spatialphase*0.19);
                var contactage = params.y;
                var releaseage = d.z;
                var recoverytime = max(params.w, 0.001);
                var recoveryprogress = clamp(releaseage/recoverytime, 0.0, 1.0);
                var recovery = (1.0 - recoveryprogress)*(1.0 - recoveryprogress) +
                sin(recoveryprogress*3.141592654*lerp(2.0, 3.0, variation))*(1.0 - recoveryprogress)*0.10;
                response = smoothstep(0.0, lerp(0.045, 0.085, variation), contactage)*recovery;
                var edgefade = 1.0 - smoothstep(0.45, 1.0, normalizeddistance);
                var fallbackdir = float2(cos(spatialphase), sin(spatialphase));
                var playerdir = d.xy;
                var flatteningdir = djk_select(fallbackdir, radialdir, distancefromimpulse > 0.05);
                if(length(playerdir) > 0.001) {
                    flatteningdir = normalize(flatteningdir + normalize(playerdir)*lerp(0.12, 0.28, normalizeddistance));
                }
                bend += flatteningdir*(grassImpulseControl.x*intensity*1.483529864*edgefade*response);
            }
        }
    }
    let magnitude = length(bend);
    // XY retains the actual upstream angular vector for the tuft arc. Godot
    // consumes its direction and the normalized remaining upright factor.
    return float3(bend, 1.0 - clamp(magnitude / 1.483529864, 0.0, 1.0));
}


// grassWorldVertex wind terms from glsl/grass.cfg. Existing JKA weather supplies
// direction and strength; the existing repeating noise texture replaces tex4.
float2 tuft_wind(float3 root, float random, float time, float world_angle, float weather_speed) {
    let source_xy = root.xz / (36.0 / 7.0);
    let winddir = float2(cos(world_angle), sin(world_angle));
    let scroll = -winddir * (time * 0.1);
    let gustnoise = wp_sample_level(wind_noise, noise_sampler, source_xy * 0.05 + scroll, 0.0).r * 2.0 - 1.0;
    let detailnoise = wp_sample_level(wind_noise, noise_sampler, source_xy * 0.25 + scroll * 1.371 + float2(0.413, 0.719), 0.0).r * 2.0 - 1.0;
    let localstrength = max(0.0, 1.0 + gustnoise * 0.55 + detailnoise * 0.2);
    let localdir = normalize(winddir + float2(-winddir.y, winddir.x) * (detailnoise * 0.2));
    let phase = 6.283185307 * (frac(time / 3.0) + random + dot(source_xy, float2(0.015, 0.015 * 1.371)));
    return localdir * (sin(phase) * (0.2 * weather_speed / 0.375) * localstrength);
}
