

float4 vertex_wave_gens(float4 color) {
var djk_out = color;
    let time = shader_stage_time();
    if (((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let g = rgb_wave_color(3u, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        djk_out.a = clamp(wave_value(0u, material.wave_alpha, time), 0.0, 1.0);
    }
    return djk_out;
}


float2 apply_tc_mods(float2 base_uv, float3 world_pos) {
    var uv = base_uv;
    let time = shader_stage_time();
    {
let a = material.mods[0u];
let b = material.mods[1u];

            
            
            
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        
    }
    {
let a = material.mods[2u];
let b = material.mods[3u];

            let value = a.y + a.z * tc_stretch_wave(5u, djk_select(a.w + time*b.x, (time+a.w)*b.x, 5u == 5u));
            if ((abs(value) > 1.0e-6)) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        
    }
    {
let a = material.mods[4u];
let b = material.mods[5u];

            
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        
    }
    {
let a = material.mods[6u];
let b = material.mods[7u];

            let now = a.w + time * b.x;
            let wave = float2(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_pos.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        
    }
    return uv;
}


float2 generated_uv(VertexIn input) {
let n = normalize(input.normal);
let view = normalize(camera.camera_pos_time.xyz - input.position);
let reflected = reflect(-view, n);
return apply_tc_mods(float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5), input.position);
}
