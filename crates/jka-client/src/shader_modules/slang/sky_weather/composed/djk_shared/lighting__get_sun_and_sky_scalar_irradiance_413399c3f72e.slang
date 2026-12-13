
SunAndSky get_sun_and_sky_scalar_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float3 djk_point, float3 sun_direction) {
    let r = length(djk_point);
    let mu_s = dot(djk_point, sun_direction) / r;
    let sky = get_irradiance(atmosphere, irradiance_texture, linear_sampler, r, mu_s) * 2.0 * naval_sky_bruneton_PI;
    let sun = atmosphere.solar_irradiance * get_transmittance_to_sun(atmosphere, transmittance_texture, r, mu_s);
    return make_SunAndSky(sun, sky);
}
