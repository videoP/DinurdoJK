
Combined get_combined_scattering(AtmosphereParameters atmosphere, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    let uvwz = get_scattering_texture_uvwz_from_r_mu_mu_s_nu(atmosphere, r, mu, mu_s, nu, ray_r_mu_intersects_ground);
    let tex_coord_x = uvwz.x * float(SCATTERING_TEXTURE_NU_SIZE - 1);
    let tex_x = floor(tex_coord_x);
    let lerp = tex_coord_x - tex_x;
    let uvw_a = float3((tex_x + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let uvw_b = float3((tex_x + 1.0 + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let scattering = scattering_texture.SampleLevel(linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + scattering_texture.SampleLevel(linear_sampler, uvw_b, 0.0).rgb * lerp;
    let single_mie = single_mie_scattering_texture.SampleLevel(linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + single_mie_scattering_texture.SampleLevel(linear_sampler, uvw_b, 0.0).rgb * lerp;
    let higher_order = higher_order_scattering_texture.SampleLevel(linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + higher_order_scattering_texture.SampleLevel(linear_sampler, uvw_b, 0.0).rgb * lerp;
    return make_Combined(scattering, single_mie, higher_order);
}

float clamp_radius(AtmosphereParameters atmosphere, float r) {
    return clamp(r, atmosphere.bottom_radius, atmosphere.top_radius);
}
