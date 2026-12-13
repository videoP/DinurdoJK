
Scattered get_sky_radiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float3 camera_in, float3 view_ray, float shadow_length, float3 sun_direction) {
    var camera = camera_in;

    var r = length(camera);
    var rmu = dot(camera, view_ray);

    let distance_to_top = -rmu - safe_sqrt(rmu * rmu - r * r + atmosphere.top_radius * atmosphere.top_radius);

    if (distance_to_top > 0.0) {
        camera = camera + view_ray * distance_to_top;
        r = atmosphere.top_radius;
        rmu += distance_to_top;
    } else if (r > atmosphere.top_radius) {

        return make_Scattered(float3(0.0), float3(0.0), float3(0.0), float3(1.0));
    }
    let mu = rmu / r;
    let mu_s = dot(camera, sun_direction) / r;
    let nu = dot(view_ray, sun_direction);
    let ray_r_mu_intersects_ground = ray_intersects_ground(atmosphere, r, mu);

    let transmittance = select(ray_r_mu_intersects_ground, float3(0.0), get_transmittance_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu));
    if (shadow_length == 0.0) {
        let c = get_combined_scattering(
            atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
            linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground);
        return make_Scattered(max(c.scattering - c.higher_order, float3(0.0)), c.higher_order, c.single_mie, transmittance);
    }

    let d = shadow_length;
    let r_p = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_p = (r * mu + d) / r_p;
    let mu_s_p = (r * mu_s + d * nu) / r_p;
    let c = get_combined_scattering(
        atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
        linear_sampler, r_p, mu_p, mu_s_p, nu, ray_r_mu_intersects_ground);
    let shadow_transmittance = get_transmittance(
        atmosphere, transmittance_texture, r, mu, shadow_length, ray_r_mu_intersects_ground);
    let single = max(c.scattering - c.higher_order, float3(0.0));
    return make_Scattered(single * shadow_transmittance, c.higher_order, c.single_mie * shadow_transmittance, transmittance);
}
