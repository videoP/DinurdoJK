
SunAndSky get_sun_and_sky_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float3 djk_point, float3 normal, float3 sun_direction) {
    let r = length(djk_point);
    let mu_s = dot(djk_point, sun_direction) / r;
    let sky = get_irradiance(atmosphere, irradiance_texture, linear_sampler, r, mu_s) * (1.0 + dot(normal, djk_point) / r) * 0.5;
    let sun = atmosphere.solar_irradiance
        * get_transmittance_to_sun(atmosphere, transmittance_texture, r, mu_s)
        * max(dot(normal, sun_direction), 0.0);
    return make_SunAndSky(sun, sky);
}
