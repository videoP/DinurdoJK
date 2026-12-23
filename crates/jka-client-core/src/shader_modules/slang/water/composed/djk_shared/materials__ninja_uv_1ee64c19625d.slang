float2 ninja_uv(float2 xz) {
    let uv = (xz - ninja_host.domain.xy) / ninja_host.domain.z;
    return float2(uv.x, -uv.y) + 0.5;
}
float ninja_domain_share(float2 uv) {
    
    return 1.0 - smoothstep(0.45, 0.5, max(abs(uv.x - 0.5), abs(uv.y - 0.5)));
}
