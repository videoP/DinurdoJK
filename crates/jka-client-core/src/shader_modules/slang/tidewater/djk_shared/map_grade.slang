// r_ponlaiMapGrade (map_grade.rs) for the relight compositors and the map's own light. The includer
// binds `water_grade` and its LUT after tw_water_grade.slang.
// The average grey surface the grade is fitted to: map_grade.rs SURFACE.
static const float MAP_GRADE_SURFACE = 0.18;
// The grade of what that surface shows under this light, by the cvar's strength (mode.z).
float3 map_graded_light(float3 light, SamplerState linear_sampler) {
    if (water_grade.mode.x < 0.5) { return light; }
    let graded = djkWaterGrade(light * MAP_GRADE_SURFACE, float3(0.0), 1.0, linear_sampler) / MAP_GRADE_SURFACE;
    return lerp(light, graded, water_grade.mode.z);
}
// The same where only `share` of the light is daylight: rooms keep their colours.
float3 map_graded_daylight(float3 light, float share, SamplerState linear_sampler) {
    return lerp(light, map_graded_light(light, linear_sampler), share);
}
