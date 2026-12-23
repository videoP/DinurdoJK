// WP04 source candidate. Reference: crates/jka-client-core/src/ocean_interaction.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
struct Input {
    float4 position;
    float4 motion;
};
struct Params {
    float4 region;
    float4 source;
    float4 bounds;
    uint4 indices;
    float4 mask_bounds;
    uint4 mask_tiles;
    float4 tuning;
    Input inputs[16];
};
[[vk::binding(0, 0)]] Texture2DArray<float4> previous : register(t0, space0);
[[vk::binding(1, 0)]] [vk::image_format("rg32f")] RWTexture2DArray<float2> next : register(u1, space0);
[[vk::binding(2, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> published : register(u2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> wet : register(u3, space0);
[[vk::binding(4, 0)]] StructuredBuffer<float4> triangles : register(t4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<Params> p : register(b5, space0);

uint cell_index(int2 cell) { return p.indices.x * 65536u + uint(cell.y) * 256u + uint(cell.x); }
bool inside(int2 cell) { return all(cell >= int2(0)) && all(cell < int2(256)); }
bool is_wet(int2 cell) {
    if (!inside(cell)) { return false; }
    return wet[cell_index(cell)] != 0u;
}
bool outline(float2 world) {
    if (any(world < p.bounds.xy) || any(world > p.bounds.zw)) { return false; }
    if (p.indices.w == 0u) { return true; }
    let tile_xy = uint2(clamp(
        floor((world - p.mask_bounds.xy) / max(p.mask_bounds.zw - p.mask_bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (p.mask_tiles[tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    for (var i = 0u; i < p.indices.w; i++) {
        let t = triangles[(p.indices.z + i) * 2u];
        let a = t.xy; let b = t.zw; let c = triangles[(p.indices.z + i) * 2u + 1u].xy;
        if (any(world < min(min(a,b),c) - float2(0.75)) || any(world > max(max(a,b),c) + float2(0.75))) { continue; }
        let ab = b-a; let bc = c-b; let ca = a-c;
        let e = float3((ab.x*(world.y-a.y)-ab.y*(world.x-a.x))/max(length(ab),0.0001),
            (bc.x*(world.y-b.y)-bc.y*(world.x-b.x))/max(length(bc),0.0001),
            (ca.x*(world.y-c.y)-ca.y*(world.x-c.x))/max(length(ca),0.0001));
        if (all(e >= float3(-0.75)) || all(e <= float3(0.75))) { return true; }
    }
    return false;
}
[shader("compute")]
[numthreads(8, 8, 1)]
void coverage(uint3 id : SV_DispatchThreadID) {
    let cell = int2(id.xy);
    let world = p.region.xy + (float2(id.xy) + float2(0.5)) * p.region.w;
    wet[cell_index(cell)] = ((outline(world)) ? (1u) : (0u));
}
float2 source_state(int2 cell) {
    if (p.source.z > 0.5 || !is_wet(cell)) { return float2(0.0); }
    let shift = int2(round((p.region.xy - p.source.xy) / p.region.w));
    let source_cell = cell + shift;
    if (!inside(source_cell)) { return float2(0.0); }
    return previous.Load(int4(source_cell, int(p.indices.x), 0)).xy;
}
float falloff(float a, float x) {
    let ax = a*x; let ax2 = ax*ax;
    return ax / (1.0 + ax2*ax2*ax2);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void step(uint3 id : SV_DispatchThreadID) {
    let cell = int2(id.xy); let layer = int(p.indices.x);
    if (!is_wet(cell)) { next[int3(cell, layer)] = (float4(0.0)).xy; return; }
    let state = source_state(cell); let h = state.x;
    let dt = p.source.w; let dx = p.region.w;

    let axial = source_state(cell+int2(1,0)).x + source_state(cell+int2(-1,0)).x
        + source_state(cell+int2(0,1)).x + source_state(cell+int2(0,-1)).x;
    let diagonal = source_state(cell+int2(1,1)).x + source_state(cell+int2(-1,1)).x
        + source_state(cell+int2(1,-1)).x + source_state(cell+int2(-1,-1)).x;
    let c = min(80.0, 0.65 * dx / max(dt,0.0001));
    var velocity = state.y + dt*c*c/(dx*dx) * (4.0*axial + diagonal - 20.0*h)/6.0;
    let world = p.region.xy + (float2(id.xy)+float2(0.5))*dx;
    for (var i = 0u; i < p.indices.y; i++) {
        let input_value = p.inputs[i]; let offset = world-input_value.position.xy;
        if (input_value.motion.w > 0.5) {

            let sigma=max(input_value.position.z*0.4,dx);
            let r2=dot(offset,offset)/(sigma*sigma);
            if (r2 < 12.25) {
                let normal=input_value.motion.z*(1.0-0.5*r2);
                let tangential=dot(offset/sigma,input_value.motion.xy);
                velocity += input_value.position.w*(normal+tangential)*exp(-0.5*r2);
            }
            continue;
        }
        let distance = length(offset); let signed_distance = distance-input_value.position.z;
        if (abs(signed_distance) > 3.5*dx) { continue; }
        let normal = offset/max(distance,0.0001);
        var horizontal = sign(signed_distance) * dot(normal,input_value.motion.xy)
            * falloff(1.43/(2.0*dx),abs(signed_distance));
        if (signed_distance < 0.0) { horizontal *= 1.55; }
        let vertical = -input_value.motion.z * falloff(1.67/(2.0*dx),signed_distance);
        velocity += dt*input_value.position.w*0.65*(horizontal+vertical)*1.65;
    }
    velocity *= exp(-p.tuning.x*dt);
    var height = (h+dt*velocity)*exp(-p.tuning.y*dt);
    let uv = (float2(id.xy)+float2(0.5))/256.0;
    let edge = min(min(uv.x,uv.y),min(1.0-uv.x,1.0-uv.y));
    var sponge = 1.0;
    if (p.tuning.z > 0.0) {
        sponge = pow(lerp(0.80,1.0,smoothstep(0.0,p.tuning.z*1.5,edge)),dt*48.0);
    }
    height *= sponge; velocity *= sponge;

    if (!(abs(height) < 1e10) || !(abs(velocity) < 1e10)) { height=0.0; velocity=0.0; }
    next[int3(cell, layer)] = (float4(height,velocity,0.0,0.0)).xy;
}
float final_height(int2 cell) {
    if (!is_wet(cell)) { return 0.0; }
    return previous.Load(int4(cell, int(p.indices.x), 0)).x;
}
float faded_height(int2 cell) {
    if (!inside(cell)) { return 0.0; }
    let uv=(float2(cell)+float2(0.5))/256.0;
    let edge=min(min(uv.x,uv.y),min(1.0-uv.x,1.0-uv.y));
    if (p.tuning.z <= 0.0) { return final_height(cell); }
    return final_height(cell)*smoothstep(0.0,p.tuning.z,edge);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void publish(uint3 id : SV_DispatchThreadID) {
    let cell=int2(id.xy);
    let slope=float2(faded_height(cell+int2(1,0))-faded_height(cell+int2(-1,0)),
        faded_height(cell+int2(0,1))-faded_height(cell+int2(0,-1)))/(2.0*p.region.w);

    published[int3(cell, int(p.indices.x))] = float4(clamp(float3(faded_height(cell),slope),float3(-65504.0),float3(65504.0)),0.0);
}
