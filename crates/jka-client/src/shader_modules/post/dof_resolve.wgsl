// Generated from slang/post_ui/dof_resolve.slang by compile_gameplay_blur.ps1.
// @djk-section dof_resolve
fn dof_vertical_resolve( gathered_0 : texture_2d<f32>,  sampler_0 : sampler,  uv_0 : vec2<f32>,  color_0 : vec3<f32>,  radius_0 : f32,  quality_0 : f32,  viewport_height_0 : f32) -> vec3<f32>
{
    var center_0 : vec4<f32> = (textureSampleLevel((gathered_0), (sampler_0), (uv_0), (0.0f)));
    if((center_0.w) < 0.5f)
    {
        return color_0;
    }
    var high_quality_0 : bool;
    if(quality_0 > 1.5f)
    {
        high_quality_0 = true;
    }
    else
    {
        if(quality_0 > 0.5f)
        {
            high_quality_0 = radius_0 >= 6.0f;
        }
        else
        {
            high_quality_0 = false;
        }
    }
    var texel_0 : vec2<f32> = vec2<f32>(0.0f, 1.0f / max(viewport_height_0, 1.0f));
    var blurred_0 : vec3<f32>;
    if(high_quality_0)
    {
        var scale_0 : f32 = radius_0 / 7.30294084548950195f;
        var o1_0 : vec2<f32> = vec2<f32>((1.45842957496643066f * scale_0)) * texel_0;
        var o2_0 : vec2<f32> = vec2<f32>((3.40398478507995605f * scale_0)) * texel_0;
        var o3_0 : vec2<f32> = vec2<f32>((5.35180568695068359f * scale_0)) * texel_0;
        var o4_0 : vec2<f32> = vec2<f32>((7.30294084548950195f * scale_0)) * texel_0;
        blurred_0 = center_0.xyz * vec3<f32>(0.13357122242450714f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o1_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o1_0), (0.0f))).xyz) * vec3<f32>(0.23330843448638916f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o2_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o2_0), (0.0f))).xyz) * vec3<f32>(0.13592781126499176f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o3_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o3_0), (0.0f))).xyz) * vec3<f32>(0.05138317868113518f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o4_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o4_0), (0.0f))).xyz) * vec3<f32>(0.01259496994316578f);
    }
    else
    {
        var scale_1 : f32 = radius_0 / 3.23076915740966797f;
        var o1_1 : vec2<f32> = vec2<f32>((1.38461542129516602f * scale_1)) * texel_0;
        var o2_1 : vec2<f32> = vec2<f32>((3.23076915740966797f * scale_1)) * texel_0;
        blurred_0 = center_0.xyz * vec3<f32>(0.22702702879905701f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o1_1), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o1_1), (0.0f))).xyz) * vec3<f32>(0.31621623039245605f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o2_1), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o2_1), (0.0f))).xyz) * vec3<f32>(0.07027027010917664f);
    }
    return mix(color_0, blurred_0, vec3<f32>(smoothstep(0.20000000298023224f, 1.25f, radius_0)));
}
// @djk-endsection
