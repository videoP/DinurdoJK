// Change the reference chromaticity while retaining relative directional hue
// and peak radiance. The roughest zenith sample represents the source tint.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var out_atlas: texture_storage_2d<rgba16float,write>;
@group(0) @binding(2) var<uniform> tint: vec4<f32>;
@compute @workgroup_size(8,8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(out_atlas)) { return; }
    let at = vec2<i32>(id.xy);
    let texel = textureLoad(source, at, 0);
    let rgb = max(texel.rgb, vec3<f32>(0.0));
    let peak = max(rgb.r, max(rgb.g, rgb.b));
    // CubeUV's last 16x16 mip, +Y face center (shared ABI).
    let reference = max(textureLoad(source, vec2<i32>(312, i32(textureDimensions(source).y)-56), 0).rgb, vec3<f32>(0.0));
    let ref_peak = max(reference.r, max(reference.g, reference.b));
    let filtered = rgb * tint.rgb / max(reference, vec3<f32>(max(ref_peak*0.01, 1e-8)));
    let maximum = max(filtered.r, max(filtered.g, filtered.b));
    let recolored = select(tint.rgb * peak, filtered * (peak / max(maximum, 1e-8)), maximum > 1e-8);
    textureStore(out_atlas, at, vec4<f32>(recolored, dot(recolored, vec3<f32>(0.2126, 0.7152, 0.0722))));
}
