// Native river whitewater (SW_River_Secondary_Emitter): particle layout,
// Niagara GPU random numbers and curve LUTs, shared by the update kernel and
// the sprite draw. Copyright Epic Games, Inc. All Rights Reserved.
// See secondary.rs; the RIVER_SPRAY_* constants are generated there.

struct RiverSprayParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 size;
    float4 misc;
    int4 state;
};

RiverSprayParticle djk_make_RiverSprayParticle(float4 v_position_age, float4 v_velocity_lifetime, float4 v_size, float4 v_misc, int4 v_state) { RiverSprayParticle r = (RiverSprayParticle)0; r.position_age = v_position_age; r.velocity_lifetime = v_velocity_lifetime; r.size = v_size; r.misc = v_misc; r.state = v_state; return r; }

static const int RIVER_SPRAY_DO_RECYCLE = 1;

static const int RIVER_SPRAY_DO_REJECTION = 2;

// NiagaraEmitterInstanceShader.usf rand3/rand4. Two's-complement wrapping is
// identical in u32, and the 24 kept bits do not depend on the shift's sign.
float3 river_spray_rand3(int s1, int s2, int s3, int s4) {
    let packed = s4 | asint(asuint(s3) << 16u);
    var v = asuint(int3(s1, s2, packed)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return float3((v >> uint3(8u)) & uint3(0x00ffffffu)) / 16777216.0;
}

float4 river_spray_rand4(int s1, int s2, int s3, int s4) {
    var v = asuint(int4(s4, s1, s2, s3)) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return float4((v >> uint4(8u)) & uint4(0x00ffffffu)) / 16777216.0;
}

float river_spray_size_scale(float normalized_age) {
    var lut = RIVER_SPRAY_SIZE_LUT;
    let last = RIVER_SPRAY_SIZE_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}

// GetCurveLUTIndices with LUTMinTime 0 and LUTInvTimeRange 1 (no serialized
// override), then lerp of the two LUT entries.
float river_spray_alpha(float normalized_age) {
    var lut = RIVER_SPRAY_ALPHA_LUT;
    let last = RIVER_SPRAY_ALPHA_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}

// Exponent-bit test; independent of fast-math NaN assumptions.
bool river_spray_finite3(float3 v) {
    return all((asuint(v) & uint3(0x7f800000u)) != uint3(0x7f800000u));
}
