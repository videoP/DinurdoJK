// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section weather_wind_offset_jka
fn weather_wind_offset_jka(time: f32) -> vec2<f32> {
    return sim.weather.xy * time;
}
// @djk-endsection
