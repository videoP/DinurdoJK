

float4 ocean_cubic_weights(float a) {
let a2 = a*a;
    let a3 = a2*a;
    return float4(
        -a3 + a2*3.0 - a*3.0 + 1.0,
        a3*3.0 - a2*6.0 + 4.0,
        -a3*3.0 + a2*3.0 + a*3.0 + 1.0,
        a3
    ) / 6.0;
}


float4 ocean_texture_bicubic(float3 coords) {
let dims_u = textureDimensions(ocean_normal, 0);
    let dims = float2(float(dims_u.x), float(dims_u.y));
    let dims_inv = float2(1.0) / dims;
    let uv_texel = coords.xy * dims + float2(0.5);
    let fuv = frac(uv_texel);
    let wx = ocean_cubic_weights(fuv.x);
    let wy = ocean_cubic_weights(fuv.y);
    let g = float4(
        wx.x + wx.y,
        wx.z + wx.w,
        wy.x + wy.y,
        wy.z + wy.w
    );
    let base = floor(uv_texel);
    let h = float4(
        wx.y / max(g.x, 1e-8) - 1.5 + base.x,
        wx.w / max(g.y, 1e-8) + 0.5 + base.x,
        wy.y / max(g.z, 1e-8) - 1.5 + base.y,
        wy.w / max(g.w, 1e-8) + 0.5 + base.y
    ) * float4(dims_inv.x, dims_inv.x, dims_inv.y, dims_inv.y);
    let w = float2(
        g.x / max(g.x + g.y, 1e-8),
        g.z / max(g.z + g.w, 1e-8)
    );
    let layer = int(coords.z);
    let bottom = lerp(
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.y, h.w), layer, 0.0),
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.x, h.w), layer, 0.0),
        w.x
    );
    let top = lerp(
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.y, h.z), layer, 0.0),
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.x, h.z), layer, 0.0),
        w.x
    );
    return lerp(bottom, top, w.y);
}


float ocean_smith_masking_shadowing(float cos_theta, float alpha) {
let safe_sin = sqrt(max(1.0 - cos_theta*cos_theta, 1e-8));
    let a = cos_theta / max(alpha * safe_sin, 1e-8);
    let a_sq = a*a;
    return djk_select(0.0, (1.0 - 1.259*a + 0.396*a_sq) / max(3.535*a + 2.181*a_sq, 1e-8), a < 1.6);
}


float ocean_ggx_distribution(float cos_theta, float alpha) {
let a_sq = alpha*alpha;
    let d = 1.0 + (a_sq - 1.0) * cos_theta * cos_theta;
    return a_sq / max(3.14159265359 * d*d, 1e-8);
}


float3 ocean_environment(VertexOut input, float3 n, float3 view_dir, float ibl_roughness) {
if ((ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.z > 0.5)) {
        let slot = planar_slot_for_surface(input, false);
        if ((slot >= 0)) {
            let tilt = n - float3(0.0, sign(n.y), 0.0);
            let perturb = (mul(float4(tilt, 0.0), camera.view_proj)).xy * float2(1.0,-1.0);
            let offset = clamp(perturb, float2(-1.0), float2(1.0)) * planar_reflection.viewport.xy * ocean_optics.params.y;
            return sample_planar_reflection(input.clip_position.xy + offset, slot, ibl_roughness > 0.25).rgb;
        }
    }
    if ((ENABLE_PBR && (lighting_settings.feature_flags.w & 256u) != 0u && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u)) {
        let reflection = reflect(-view_dir, n);
        let jka_reflection = normalize(float3(reflection.x, -reflection.z, reflection.y));
        let mip_count = max(textureNumLevels(reflection_probe_texture), 1u);
        let lod = clamp(ibl_roughness, 0.0, 1.0) * float(mip_count - 1u);
        return textureSampleLevel(
            reflection_probe_texture,
            reflection_probe_sampler,
            jka_reflection,
            lod
        ).rgb;
    }
    if (((lighting_settings.feature_flags.w & 255u) >= 1u && ocean.sky_ambient.w > 0.5)) {
        return sample_map_sky_renderer(reflect(-view_dir, n), ibl_roughness);
    }
    return float3(0.0);
}
