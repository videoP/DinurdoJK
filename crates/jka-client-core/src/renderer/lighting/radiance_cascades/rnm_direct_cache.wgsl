// Cached-only irradiance sampling. Appended to the RNM bake module.
@group(1) @binding(16) var baked_direct_input:texture_2d_array<f32>;
// Cache stores lamp irradiance/pi and unit-sun incident cosine. Negative
// components denote unavailable data; legitimate zero (shadow) is valid.
fn direct_at(tri:u32,uv:vec2<f32>)->vec4<f32>{
    let missing=vec4<f32>(-1.0);
    if (textureDimensions(baked_direct_input,0).y<=1u || tri==NONE || tri>=arrayLength(&bake_pages)){return missing;}
    let layer=bake_pages[tri];
    if (layer>=textureNumLayers(baked_direct_input)){return missing;}
    let header=textureLoad(baked_direct_input,vec2<i32>(0),i32(layer),0);
    if (header.w!=1.0 || header.z==0.0 || any(header.xy<vec2<f32>(1.0))){return missing;}
    if (any(uv<vec2<f32>(0.0))||any(uv>=vec2<f32>(1.0))){return missing;}
    let pixel=floor(uv*header.xy);
    // Require the sample centre to be on this triangle, not merely in its UV
    // bounding box. Reject degenerate UVs and tiny triangles (explicit rays).
    let t=scene[2u]+tri*4u;
    let a=v2(scene[t]*15u+5u);let b=v2(scene[t+1u]*15u+5u);let c=v2(scene[t+2u]*15u+5u);
    let e=b-a;let f=c-a;let d=(pixel+0.5)/header.xy-a;
    let det=e.x*f.y-e.y*f.x;
    if(abs(det)<1e-12){return missing;}
    let u=(d.x*f.y-d.y*f.x)/det;let v=(e.x*d.y-e.y*d.x)/det;
    if(u<0.0||v<0.0||u+v>1.0){return missing;}
    return textureLoad(baked_direct_input,vec2<i32>(pixel)+vec2<i32>(0,1),i32(layer),0);
}
fn bake_direct_reflected(position:vec3<f32>,n:vec3<f32>,albedo:vec3<f32>)->vec3<f32>{
    if (!bake_explicit_path){return reflected(position,n,albedo);}
    let cached=direct_at(hit_triangle,hit_lightmap_uv);
    var incoming=vec3<f32>(0.0);
    let flags=camera.counts.w;
    if ((flags&SUN_BOUNCE)!=0u){if(cached.w>=0.0){incoming+=cached.w*camera.sun_irradiance.xyz;}else{incoming+=sun_or_moon(position,n,camera.sun_direction,camera.sun_irradiance.xyz);}}
    if ((flags&MOON_BOUNCE)!=0u){if(cached.w>=0.0){incoming+=cached.w*camera.moon_irradiance.xyz;}else{incoming+=sun_or_moon(position,n,camera.moon_direction,camera.moon_irradiance.xyz);}}
    if ((flags&MAP_LAMPS)!=0u){if(all(cached.rgb>=vec3<f32>(0.0))){incoming+=cached.rgb*PI;}else{incoming+=map_lamp_irradiance(position,n);}}
    if ((flags&LOCAL_BOUNCE)!=0u){incoming+=local_irradiance(position,n);}
    return clamp(albedo,vec3<f32>(0.0),vec3<f32>(1.0))*incoming/PI;
}

