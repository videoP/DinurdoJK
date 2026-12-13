

float2 additive_transform_uv(float2 raw, Material m) {
var uv = raw;
    let time = additive_time(m);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if ((i >= m.header.y)) { break; }
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            let scroll = a.yz * time;
            uv += scroll - floor(scroll);
        } else if ((kind == 2u)) {
            uv *= a.yz;
        } else if ((kind == 3u)) {
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if ((kind == 4u)) {
            uv = float2(uv.x * a.y + uv.y * a.z + a.w,
                           uv.x * b.x + uv.y * b.y + b.z);
        }
    }
    return uv;
}


float2 additive_untransform_uv(float2 modified, Material m) {
var uv = modified;
    let time = additive_time(m);
    for (var j = 0u; j < 4u; j = j + 1u) {
        if ((j >= m.header.y)) { break; }
        let i = m.header.y - 1u - j;
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            let scroll = a.yz * time;
            uv -= scroll - floor(scroll);
        } else if ((kind == 2u)) {
            uv /= a.yz;
        } else if ((kind == 3u)) {
            let radians = a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if ((kind == 4u)) {
            let determinant = a.y * b.y - a.z * b.x;
            let p = uv - float2(a.w, b.z);
            uv = float2((p.x * b.y - p.y * a.z) / determinant,
                           (p.y * a.y - p.x * b.x) / determinant);
        }
    }
    return uv;
}
