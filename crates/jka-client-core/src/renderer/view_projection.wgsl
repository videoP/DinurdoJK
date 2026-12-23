// Inverse lens projection. Camera coordinates: +X right, +Y up, +Z forward.
struct Params { extents: vec4f, lens: vec4f };
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> params: Params;
struct VsOut { @builtin(position) position: vec4f, @location(0) uv: vec2f };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return VsOut(vec4f(uv.x*2.0-1.0,1.0-uv.y*2.0,0.0,1.0),uv);
}
@fragment fn fs_main(input: VsOut) -> @location(0) vec4f {
    let p = (input.uv*vec2f(2.0,-2.0)+vec2f(-1.0,1.0))*params.extents.zw;
    let mode = u32(params.lens.x);
    let strength = params.lens.y;
    var q = p;
    if mode == 1u {
        let d = strength;
        let a = d+1.0;
        let lon = atan2(p.x,a)+asin(clamp(p.x*d/sqrt(a*a+p.x*p.x),-1.0,1.0));
        let c = cos(lon);
        q = vec2f(tan(lon),p.y*(d+c)/(a*c));
    } else if mode == 2u {
        let r = strength * length(p);
        if r > 0.000001 { q = p*(tan(r)/r); }
    } else if mode == 3u {
        let angle = strength * p;
        q = vec2f(tan(angle.x),tan(angle.y)/cos(angle.x))/strength;
    }
    let uv = q/params.extents.xy*vec2f(0.5,-0.5)+0.5;
    return textureSampleLevel(source,samp,clamp(uv,vec2f(0.0),vec2f(1.0)),0.0);
}
