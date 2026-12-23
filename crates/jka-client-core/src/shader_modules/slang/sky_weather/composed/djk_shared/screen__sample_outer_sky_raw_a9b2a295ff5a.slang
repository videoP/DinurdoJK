
float4 sample_outer_sky_raw(float3 d) {
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        let inv = 1.0 / max(a.x, 0.0000001);
        if (d.x >= 0.0) {
            return sky_rt.Sample(sky_sampler, sky_uv(-d.y * inv, d.z * inv));
        }
        return sky_lf.Sample(sky_sampler, sky_uv(d.y * inv, d.z * inv));
    }
    if (a.y >= a.x && a.y >= a.z) {
        let inv = 1.0 / max(a.y, 0.0000001);
        if (d.y >= 0.0) {
            return sky_bk.Sample(sky_sampler, sky_uv(d.x * inv, d.z * inv));
        }
        return sky_ft.Sample(sky_sampler, sky_uv(-d.x * inv, d.z * inv));
    }
    let inv = 1.0 / max(a.z, 0.0000001);
    if (d.z >= 0.0) {
        return sky_up.Sample(sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sky_dn.Sample(sky_sampler, sky_uv(-d.y * inv, d.x * inv));
}

float4 sample_outer_sky(float3 d) {
    return outer_sky_identity_light(sample_outer_sky_raw(d));
}

float4 sample_sky_cost_probe(float3 d, uint probe) {
    if (probe == 1u) {
        return float4(0.2, 0.4, 0.6, 1.0);
    }
    if (probe == 2u) {
        return sky_rt.Sample(sky_sampler, float2(0.5, 0.5));
    }
    if (probe == 3u) {
        let inv = 1.0 / max(abs(d.z), 0.0000001);
        return sky_up.Sample(sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sample_outer_sky(d);
}
