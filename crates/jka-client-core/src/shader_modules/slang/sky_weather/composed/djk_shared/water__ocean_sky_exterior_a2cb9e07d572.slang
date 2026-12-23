
bool ocean_sky_exterior(float2 position) {
    return ocean.authored_plane.w > 1.5
        && (any(position < ocean.authored_bounds.xy)
            || any(position > ocean.authored_bounds.zw));
}

struct CoastalParams {
    float4 grid;
    uint4 control;
    float4 limits;
};
