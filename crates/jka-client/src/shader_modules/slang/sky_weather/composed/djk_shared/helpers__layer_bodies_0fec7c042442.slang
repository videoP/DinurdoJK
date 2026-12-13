
float4 layer_bodies() {
    let thickness = clouds.density_scales * (clouds.max_layer_heights - clouds.min_layer_heights) * (clouds.medium.x + clouds.medium.y);
    return saturate4(thickness / LAYER_BODY_DEPTH);
}
