// r_tidewaterDiveLamp: the one dive lamp model for every receiver under Tidewater water (BSP, models,
// corals, fish) with dynamic lights on; twDiveLampOverlay replaces it when they are off. renderer/dive_lamp.rs packs it; metres.
// Range window and absorption: Tidewater LocalLights.js:70-93. The beam is directional: no wide spill.
// at: position, range (0 = off). aim: beam direction, outer cone cosine. torch: RGB, inner cone cosine.
float3 twDiveLamp(float4 at, float4 aim, float4 torch, float3 P, float3 N, float3 sigT) {
    let d = at.xyz - P;
    let d2 = dot(d, d);
    let range2 = at.w * at.w;
    if (d2 >= range2) { return float3(0.0); }
    let r = sqrt(max(d2, 1e-6));
    let L = d / r;
    let cone = smoothstep(aim.w, torch.w, dot(-L, aim.xyz));
    // smooth range window (1 - (d/r)^4)^2 on the inverse-square law
    let x = d2 / range2;
    let win = 1.0 - x * x;
    // DinurdoJK: softer than Tidewater's 1 / (d2 + 0.15), which needs auto exposure. A torch's virtual source
    // sits behind its reflector (2 m here); 1 at 1 m, so strength 1 is the source study's torch colour there.
    let falloff = 5.0 / (d2 + 4.0);
    // Beer-Lambert from the lamp to the surface: red dies within metres. The view leg is the composite's.
    return torch.rgb * exp(-sigT * r) * (max(dot(N, L), 0.0) * cone * win * win * falloff);
}
// r_dynamicLights off: no receiver runs the lamp. The underwater composite brightens the finished picture
// by this instead: the cone and a soft fade with distance, no surface normal. Same parameters as above.
float3 twDiveLampOverlay(float4 at, float4 aim, float4 torch, float3 P, float3 sigT) {
    let d = P - at.xyz;
    let d2 = dot(d, d);
    let range2 = at.w * at.w;
    if (d2 >= range2) { return float3(0.0); }
    let r = sqrt(max(d2, 1e-6));
    let win = 1.0 - d2 / range2;
    return torch.rgb * exp(-sigT * r) * (smoothstep(aim.w, torch.w, dot(d / r, aim.xyz)) * win * win);
}
// Highlight rolloff ahead of an 8-bit scene target, which would clip bright surfaces flat before the
// water is composited over them. Khronos neutral compression, as the lamp's source tonemaps
// (GLSL Studies example-ribbed-wreck tonemapNeutral), without its black offset.
float3 twHighlightRolloff(float3 c) {
    let start = 0.76;
    let peak = max(c.r, max(c.g, c.b));
    if (peak < start) { return c; }
    let d = 1.0 - start;
    let compressed = 1.0 - d * d / (peak + d - start);
    let g = 1.0 - 1.0 / (0.15 * (peak - compressed) + 1.0);
    return lerp(c * (compressed / peak), float3(compressed), g);
}
