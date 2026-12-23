
float depth_at_uv(float2 uv) {
    let dims = djk_dimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let pixel = int2(
        int(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
        int(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
    );
    return depth_at_pixel(pixel);
}
