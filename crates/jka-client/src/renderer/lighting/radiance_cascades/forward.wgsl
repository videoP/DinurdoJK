// Convert resolved irradiance and corresponding receiver positions into the
// existing optional GI texture slots. A position match gates forward shading.
struct Params { camera:vec4<f32>,size:vec2<u32>,_pad:vec2<u32> };
struct Receiver { position:vec4<f32>,normal:vec4<f32> };
@group(0) @binding(0) var<uniform> params:Params;
@group(0) @binding(1) var<storage,read> receivers:array<Receiver>;
@group(0) @binding(2) var<storage,read> irradiance:array<vec4<f32>>;
@group(0) @binding(3) var light_image:texture_storage_3d<rgba16float,write>;
@group(0) @binding(4) var receiver_image:texture_storage_3d<rgba16float,write>;
@compute @workgroup_size(8,8,1)
fn pack(@builtin(global_invocation_id) id:vec3<u32>) {
    if (any(id.xy>=params.size)) { return; }
    let i=id.x+id.y*params.size.x;
    let r=receivers[i];let e=irradiance[i];
    let p=vec3<i32>(vec2<i32>(id.xy),0);
    let relative=r.position.xyz-params.camera.xyz;
    if (r.position.w<=0.0 || e.w<=0.0 || !all(abs(relative)<=vec3<f32>(65504.0))) {
        textureStore(light_image,p,vec4<f32>(0.0));
        textureStore(receiver_image,p,vec4<f32>(0.0));return;
    }
    textureStore(light_image,p,vec4<f32>(clamp(e.rgb,vec3<f32>(0.0),vec3<f32>(65504.0)),1.0));
    textureStore(receiver_image,p,vec4<f32>(relative,1.0));
}
