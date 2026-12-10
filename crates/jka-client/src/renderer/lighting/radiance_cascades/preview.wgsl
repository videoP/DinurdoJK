// Visualization of raw diffuse irradiance, not a lighting composition pass.
struct Params { size:vec2<u32>, encode_srgb:u32, _pad:u32 };
@group(0) @binding(0) var<uniform> params:Params;
@group(0) @binding(1) var<storage,read> irradiance:array<vec4<f32>>;
struct VertexOut { @builtin(position) position:vec4<f32>, @location(0) uv:vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i:u32)->VertexOut {
    let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.))[i];
    return VertexOut(vec4(p,0.,1.),p*vec2(0.5,-0.5)+0.5);
}
@fragment fn fs(input:VertexOut)->@location(0) vec4<f32> {
    let p=min(vec2<u32>(clamp(input.uv,vec2(0.),vec2(1.))*vec2<f32>(params.size)),params.size-1u);
    let e=irradiance[p.x+p.y*params.size.x];
    if (e.a<=0.0) { return vec4(0.,0.,0.,1.); }
    let x=max(e.rgb,vec3(0.));
    // Fixed display mapping (no automatic exposure hiding A/B differences).
    var color=x/(1.0+x);
    if (params.encode_srgb!=0u) {
        color=select(12.92*color,1.055*pow(color,vec3(1.0/2.4))-0.055,color>vec3(0.0031308));
    }
    return vec4(color,1.);
}
