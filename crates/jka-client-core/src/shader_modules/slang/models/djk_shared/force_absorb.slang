// cg_forceAbsorbStyle. A one-second PDSOUND_ABSORBHIT pulse, in render axes.
// xyz is the chest centre. w = 2 * (64 * scale percent + 16 * power + 8 * spent
// + 4 * cutout + style) plus seconds since the hit, or ABSORB_HELD for cg_alwaysShowAbsorb. The whole body shares one field across mesh seams.
// Any age from 1 up: the pulse itself has ended there. 1.01 to 1.98: how far the
// held power has failed.
static const float ABSORB_HELD = 1.0;

struct AbsorbState {
    float age;
    float scale;
    uint style;
    bool cutout;
    // The holder spends Force: xyz is where it comes from, age runs from 0 to 1, and
    // power tells how much.
    bool spent;
    float power;
};

AbsorbState absorb_state(float tag) {
    let bits = uint(tag * 0.5);
    AbsorbState state;
    state.age = tag - 2.0 * float(bits);
    state.scale = max(0.01, 0.01 * float(bits >> 6u));
    state.style = bits & 3u;
    state.cutout = (bits & 4u) != 0u;
    state.spent = (bits & 8u) != 0u;
    state.power = float((bits >> 4u) & 3u) / 3.0;
    return state;
}

// Soften narrow crests as the model recedes.
float absorb_band(float distance_, float width, float pixel) {
    let span = max(width, pixel);
    let gap = distance_ / span;
    return (width / span) * exp(-gap * gap);
}

// A broad wave with two thinner trailing ripples. The head and boots empty
// first as the crests approach the torso.
float2 absorb_undertow(float3 p, float gap, float age, float pixel) {
    let bend = 1.6 * sin(0.29 * p.x + 5.0 * age) * cos(0.24 * p.z - 3.0 * age)
        + 0.55 * sin(0.53 * (p.z + p.y) + 7.0 * age);
    let d = gap + bend;
    let crest = absorb_band(d, 1.35, pixel);
    let wake = absorb_band(d - 5.0, 0.65, pixel) + 0.55 * absorb_band(d - 8.0, 0.42, pixel);
    return float2(0.33 * absorb_band(d - 1.8, 4.0, pixel) + crest + 0.6 * wake, crest);
}

// Two winding streams with finer strands along their edges. Project onto
// rotating axes so the spiral has no angular seam around the back.
float2 absorb_vortex(float3 p, float radius, float age, float pixel) {
    let phase = 0.24 * radius + 7.0 * age + 0.32 * sin(0.38 * p.y - 4.0 * age);
    let axis = float2(cos(phase), sin(phase));
    let d = dot(p.xz, axis);
    let spread = 1.35 + 0.7 * sin(0.63 * radius + 9.0 * age);
    let strand = absorb_band(d, 0.64, pixel);
    let fringe = absorb_band(abs(d) - spread, 0.28, pixel);
    let haze = absorb_band(d, 2.5, pixel);
    return float2(strand + 0.58 * fringe + 0.25 * haze, strand + 0.25 * fringe);
}

// Echo personalshield's counter-rotation. The broad reflection follows the
// camera, and a tighter, faster glint travels across it in the opposite direction.
float2 absorb_mirror(float3 p, float3 normal, float3 view, float age, float pixel) {
    let reflected = reflect(-view, normal);
    let a = 3.49066 * age;
    let b = -3.0 * a + 1.1;
    let ripple = 0.13 * sin(0.46 * p.y + 0.18 * p.x + 7.0 * age);
    let wide = dot(reflected, float3(cos(a), 0.38, sin(a))) + ripple;
    let fine = dot(reflected, float3(cos(b), -0.55, sin(b))) - 0.5 * ripple;
    let sheen = absorb_band(wide, 0.27, 0.05 * pixel);
    let glint = absorb_band(fine, 0.085, 0.06 * pixel);
    return float2(0.68 * sheen + 0.48 * glint, sheen * glint + 0.25 * glint);
}

// The shield while the power is only held: each style's pattern, running on
// camera time, without the flash, collapsing front and core of a hit.
float4 absorb_held_light(float3 p, float3 normal, float3 view, float pixel, uint style, float failing) {
    let t = fmod(camera.camera_pos_time.w, 1000.0);
    let radius = length(p * float3(0.72, 1.0, 0.72));
    let grazing = 1.0 - saturate(dot(normal, view));
    let rim = grazing * grazing * smoothstep(0.0, 0.24, 1.0 - grazing);
    float2 pattern;
    if (style == 1u) {
        // Crests that keep running in toward the chest.
        let gap = 18.0 * frac((radius + 22.0 * t) / 18.0) - 9.0;
        pattern = absorb_undertow(p, gap, t, pixel);
    } else if (style == 2u) {
        pattern = absorb_vortex(p, radius, 0.5 * t, pixel);
    } else {
        pattern = absorb_mirror(p, normal, view, 0.5 * t, pixel);
    }

    let blue = float3(0.012, 0.085, 0.95);
    let azure = float3(0.035, 0.32, 1.0);
    var light = blue * (0.05 + 0.6 * rim);
    light += lerp(blue, azure, saturate(pattern.y + rim)) * (0.8 * pattern.x);
    if (FORCE_FOG_BLACK) { light *= 0.5 * smoothstep(0.22, 0.95, light.b); }
    // Failing, it tears open in places that wander and flutter, and its edges light up.
    let tear = 0.5 + 0.22 * (sin(0.31 * p.x + 5.0 * t) + cos(0.27 * p.y - 4.0 * t) + sin(0.36 * p.z + 0.2 * p.y + 3.0 * t));
    let flutter = 0.5 + 0.5 * sin(29.0 * t + 2.0 * sin(17.0 * t));
    let gone = failing * (0.55 + 0.6 * flutter);
    let kept = lerp(1.0, smoothstep(gone - 0.12, gone + 0.12, tear + 0.12), saturate(8.0 * failing));
    light += azure * (1.6 * failing * kept * (1.0 - kept));
    return float4(light, saturate(0.035 + 0.18 * pattern.x + 0.22 * rim)) * kept;
}

// Force on its way out: one front that sweeps the body from where it is drawn, with
// the pattern of the style glowing in its wake.
float4 absorb_spent_light(float3 p, float3 normal, float3 view, float pixel, AbsorbState state) {
    let t = fmod(camera.camera_pos_time.w, 1000.0);
    let radius = length(p * float3(0.72, 1.0, 0.72));
    let gap = radius - 88.0 * state.age + 1.5 * sin(0.33 * p.x + 0.29 * p.z + 9.0 * t);
    let grazing = 1.0 - saturate(dot(normal, view));
    let rim = grazing * grazing * smoothstep(0.0, 0.24, 1.0 - grazing);
    let front = absorb_band(gap, 5.0, pixel);
    let wake = (1.0 - smoothstep(-2.0, 3.0, gap)) * exp(min(gap, 0.0) / 20.0);
    float2 pattern;
    if (state.style == 1u) {
        pattern = absorb_undertow(p, -gap, t, pixel);
    } else if (state.style == 2u) {
        pattern = absorb_vortex(p, radius, t, pixel);
    } else {
        pattern = absorb_mirror(p, normal, view, t, pixel);
    }
    let blue = float3(0.012, 0.085, 0.95);
    let azure = float3(0.035, 0.32, 1.0);
    let hot = float3(0.56, 0.80, 1.0);
    let amount = (0.45 + 0.75 * state.power) * (1.0 - smoothstep(0.65, 1.0, state.age));
    var light = lerp(blue, azure, saturate(pattern.y + rim)) * ((1.3 * pattern.x + 0.9 * rim) * (front + 0.8 * wake));
    light += azure * (0.35 * front) + hot * (front * (0.5 * pattern.y + 0.9 * rim));
    light *= amount;
    if (FORCE_FOG_BLACK) { light *= 0.5 * smoothstep(0.22, 0.95, light.b); }
    return float4(light, saturate(amount * (0.16 * front + 0.14 * wake * pattern.x)));
}

float4 absorb_light(float3 p, float3 normal, float3 view, float pixel, AbsorbState state) {
    let age = state.age;
    let radius = length(p * float3(0.72, 1.0, 0.72));
    let gap = radius - (37.0 - 47.0 * age);
    let flash = exp(-10.0 * age);
    let grazing = 1.0 - saturate(dot(normal, view));
    let rim = grazing * grazing * smoothstep(0.0, 0.24, 1.0 - grazing);
    let front = absorb_band(gap, 4.0, pixel);
    let remaining = 1.0 - smoothstep(1.0, 15.0, gap);
    float2 pattern;
    if (state.style == 1u) {
        pattern = absorb_undertow(p, gap, age, pixel);
    } else if (state.style == 2u) {
        pattern = absorb_vortex(p, radius, age, pixel) * (0.65 + 0.65 * front);
    } else {
        pattern = absorb_mirror(p, normal, view, age, pixel);
    }

    let core = absorb_band(radius, 8.5, pixel) * absorb_band(age - 0.69, 0.12, 0.0);
    let blue = float3(0.012, 0.085, 0.95);
    let azure = float3(0.035, 0.32, 1.0);
    let hot = float3(0.56, 0.80, 1.0);
    // The blow drives the pattern and the rim. An even fill would hide the body.
    let slam = exp(-5.0 * age);
    var light = blue * (0.065 + 0.25 * flash + 0.88 * rim + 0.14 * front);
    light += lerp(blue, azure, saturate(pattern.y + rim)) * (pattern.x * (1.0 + 1.5 * slam));
    light += hot * ((0.38 + 0.9 * slam) * pattern.y * front + (0.24 + 0.9 * slam) * rim * slam);
    // bool3: -O2 folds `hot * (c ? a : b)` into a vector select, which SPIR-V 1.3
    // only accepts with one condition per component.
    light = light * remaining + (azure + select(bool3(state.style == 2u), hot * 1.6, hot * 0.9)) * (1.5 * core);
    var cover = remaining * (0.045 + 0.23 * pattern.x + 0.29 * rim) + 0.2 * core;
    let fade = 1.0 - smoothstep(0.78, 1.0, age);
    light *= fade;
    cover *= fade;
    // Swallowed, the Force runs back out over the limbs as one ripple.
    let out_age = max(age - 0.64, 0.0);
    let out_gap = radius - 130.0 * out_age + 1.8 * sin(0.33 * p.x + 0.27 * p.y + 9.0 * age);
    let ripple = step(0.64, age) * (1.0 - smoothstep(0.80, 1.0, age))
        * (absorb_band(out_gap, 2.0, pixel) + 0.35 * absorb_band(out_gap + 6.0, 1.2, pixel));
    light += lerp(azure, hot, 0.45) * (1.3 * ripple * (0.55 + 0.45 * pattern.x + rim));
    cover += 0.15 * ripple;
    if (FORCE_FOG_BLACK) { light *= 0.5 * smoothstep(0.22, 0.95, light.b); }
    return float4(light, saturate(cover));
}
