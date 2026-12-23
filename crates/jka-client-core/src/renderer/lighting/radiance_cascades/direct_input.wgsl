@group(0) @binding(0) var<uniform> page:vec4<u32>;
@group(0) @binding(1) var lamps:texture_2d_array<f32>;
@group(0) @binding(2) var sun:texture_2d<f32>;
@group(0) @binding(3) var valid_receiver:texture_2d<u32>;
@group(0) @binding(4) var output_image:texture_storage_2d<rgba32float,write>;
// Fine lamp corrections (adaptive_sun.rs pack_local_page): 8 header words, a
// directory entry per luxel, then the tiles. Bound when page.w is 1.
@group(0) @binding(5) var<storage,read> detail:array<u32>;
// Mean lamp light of a luxel. The page holds the value at its centre; a luxel
// beside a light strip can be dark there and bright over a part of its area.
fn luxel_mean(p:vec2<i32>,centre:vec3<f32>)->vec3<f32>{
    if (page.w==0u){return centre;}
    let entry=detail[8u+u32(p.y)*page.x+u32(p.x)];
    if (entry==0u){return centre;}
    // Mean of the bilinear page the corrections refer to: 1/8, 3/4, 1/8 per axis.
    var mean=vec3<f32>(0.0);
    for (var y=-1;y<=1;y++){for (var x=-1;x<=1;x++){
        let q=clamp(p+vec2<i32>(x,y),vec2<i32>(0),vec2<i32>(page.xy)-1);
        let v=vec3<f32>(textureLoad(lamps,q,0,0).r,textureLoad(lamps,q,1,0).r,textureLoad(lamps,q,2,0).r);
        mean+=max(v,vec3<f32>(0.0))*(select(0.125,0.75,x==0)*select(0.125,0.75,y==0));
    }}
    let intervals=4u<<(entry>>30u);
    let corner=(entry&4095u)+((entry>>12u)&4095u)*4096u+4097u;
    var sum=vec3<f32>(0.0);
    for (var y=0u;y<=intervals;y++){for (var x=0u;x<=intervals;x++){
        let w=select(1.0,0.5,x==0u||x==intervals)*select(1.0,0.5,y==0u||y==intervals);
        let v=detail[corner+y*4096u+x];
        sum+=w*(vec3<f32>(f32(v&255u),f32((v>>8u)&255u),f32((v>>16u)&255u))-128.0);
    }}
    let scale=vec3<f32>(bitcast<f32>(detail[4]),bitcast<f32>(detail[5]),bitcast<f32>(detail[6]))/(127.0*f32(intervals*intervals));
    return max(mean+sum*scale,vec3<f32>(0.0));
}
@compute @workgroup_size(8,8)
fn pack_direct(@builtin(global_invocation_id) id:vec3<u32>){
    if (id.x>=page.x||id.y>page.y){return;}
    let at=vec2<i32>(id.xy);
    if (id.y==0u){if(id.x==0u){textureStore(output_image,at,vec4<f32>(vec2<f32>(page.xy),f32(page.z),1.0));}return;}
    let p=at-vec2<i32>(0,1);
    var rgb=vec3<f32>(-1.0);var flux=-1.0;
    if ((textureLoad(valid_receiver,p,0).r&0x80000000u)!=0u){
        if ((page.z&1u)!=0u){rgb=vec3<f32>(textureLoad(lamps,p,0,0).r,textureLoad(lamps,p,1,0).r,textureLoad(lamps,p,2,0).r);rgb=luxel_mean(p,rgb);}
        if ((page.z&2u)!=0u){flux=textureLoad(sun,p,0).r;}
    }
    textureStore(output_image,at,vec4<f32>(rgb,flux));
}
