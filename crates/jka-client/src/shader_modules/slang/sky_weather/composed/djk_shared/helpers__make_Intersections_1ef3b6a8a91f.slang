Intersections make_Intersections(float4 a0, float4 a1) { Intersections result; result.first = a0; result.second = a1; return result; }

Intersections ray_spheres(float3 origin, float3 direction, float4 radii) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radii * radii;
    let discriminant = b * b - 4.0 * c;
    let miss = discriminant <= float4(0.0);
    let q = sqrt(max(float4(0.0), discriminant));
    return make_Intersections(
        select(miss, float4(-1.0), (-b - q) * 0.5),
        select(miss, float4(-1.0), (-b + q) * 0.5));
}
