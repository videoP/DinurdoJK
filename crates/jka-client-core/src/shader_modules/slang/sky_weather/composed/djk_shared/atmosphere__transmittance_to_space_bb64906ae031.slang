
float3 transmittance_to_space(float3 direction, bool from_sea) {
    let origin = select(from_sea, sea_km(), camera_km());
    let r = origin.y;
    let mu = direction.y;
    let horizon = horizon_cosine(r);
    let above = float3(direction.x, max(mu, horizon + HORIZON_EDGE), direction.z);
    return get_transmittance_to_top_atmosphere_boundary(air, transmittance_table, r, above.y)
        * smoothstep(horizon - HORIZON_EDGE, horizon + HORIZON_EDGE, mu);
}
