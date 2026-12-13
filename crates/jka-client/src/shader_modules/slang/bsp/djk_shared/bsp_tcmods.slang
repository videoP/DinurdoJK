

float2 apply_tc_mods(float2 base_uv, float3 world_pos) {
var uv = base_uv;
    let time = shader_stage_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        if ((i >= material.header.y)) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            
            
            
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if ((kind == 2u)) {
            uv = uv * a.yz;
        }
        if ((kind == 3u)) {
            
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        }
        if ((kind == 4u)) {
            uv = float2(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if ((kind == 6u)) {
            let value = a.y + a.z * tc_stretch_wave(uint(b.y + 0.5), djk_select(a.w + time*b.x, (time+a.w)*b.x, uint(b.y + 0.5) == 5u));
            if ((abs(value) > 1.0e-6)) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if ((kind == 5u)) {
            let now = a.w + time * b.x;
            let wave = float2(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_pos.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}
