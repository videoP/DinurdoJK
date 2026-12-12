@group(0) @binding(0) var<uniform> page:vec4<u32>;
@group(0) @binding(1) var lamps:texture_2d_array<f32>;
@group(0) @binding(2) var sun:texture_2d<f32>;
@group(0) @binding(3) var valid_receiver:texture_2d<u32>;
@group(0) @binding(4) var output_image:texture_storage_2d<rgba32float,write>;
@compute @workgroup_size(8,8)
fn pack_direct(@builtin(global_invocation_id) id:vec3<u32>){
    if (id.x>=page.x||id.y>page.y){return;}
    let at=vec2<i32>(id.xy);
    if (id.y==0u){if(id.x==0u){textureStore(output_image,at,vec4<f32>(vec2<f32>(page.xy),f32(page.z),1.0));}return;}
    let p=at-vec2<i32>(0,1);
    var rgb=vec3<f32>(-1.0);var flux=-1.0;
    if ((textureLoad(valid_receiver,p,0).r&0x80000000u)!=0u){
        if ((page.z&1u)!=0u){rgb=vec3<f32>(textureLoad(lamps,p,0,0).r,textureLoad(lamps,p,1,0).r,textureLoad(lamps,p,2,0).r);}
        if ((page.z&2u)!=0u){flux=textureLoad(sun,p,0).r;}
    }
    textureStore(output_image,at,vec4<f32>(rgb,flux));
}
