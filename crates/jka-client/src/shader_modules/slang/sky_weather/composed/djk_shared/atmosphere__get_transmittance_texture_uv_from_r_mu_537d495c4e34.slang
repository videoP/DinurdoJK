
float2 get_transmittance_texture_uv_from_r_mu(AtmosphereParameters atmosphere, float r, float mu) {

    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);

    let rho = safe_sqrt(r * r - atmosphere.bottom_radius * atmosphere.bottom_radius);

    let d = distance_to_top_atmosphere_boundary(atmosphere, r, mu);
    let d_min = atmosphere.top_radius - r;
    let d_max = rho + h;
    let x_mu = (d - d_min) / (d_max - d_min);
    let x_r = rho / h;
    return float2(
        get_texture_coord_from_unit_range(x_mu, TRANSMITTANCE_TEXTURE_WIDTH),
        get_texture_coord_from_unit_range(x_r, TRANSMITTANCE_TEXTURE_HEIGHT));
}

float3 transmittance_texel(Texture2D<float4> transmittance_texture, int2 coord) {
    let top = int2(TRANSMITTANCE_TEXTURE_WIDTH - 1, TRANSMITTANCE_TEXTURE_HEIGHT - 1);
    return djk_load(transmittance_texture, clamp(coord, int2(0), top), 0).rgb;
}

float3 get_optical_depth_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu) {
    let uv = get_transmittance_texture_uv_from_r_mu(atmosphere, r, mu);
    let size = float2(float(TRANSMITTANCE_TEXTURE_WIDTH), float(TRANSMITTANCE_TEXTURE_HEIGHT));
    let coord = uv * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let i = int2(base);
    let t_a = transmittance_texel(transmittance_texture, i);
    let t_b = transmittance_texel(transmittance_texture, i + int2(1, 0));
    let t_c = transmittance_texel(transmittance_texture, i + int2(0, 1));
    let t_d = transmittance_texel(transmittance_texture, i + int2(1, 1));
    return lerp(lerp(t_a, t_b, f.x), lerp(t_c, t_d, f.x), f.y);
}

float3 get_transmittance_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu) {
    return exp(-get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu));
}
