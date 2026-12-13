

float3 sky_box_direction(uint face, float p, float q) {
switch (face) {
        case 0u: { return float3(1.0, -p, q); }   
        case 1u: { return float3(p, 1.0, q); }    
        case 2u: { return float3(-1.0, p, q); }   
        case 3u: { return float3(-p, -1.0, q); }  
        case 4u: { return float3(-q, -p, 1.0); }  
        default: { return float3(q, -p, -1.0); }  
    }
}


float4 sky_box_clip(float3 d) {
let position = camera.camera_pos_time.xyz + float3(d.x, d.z, -d.y) * 1024.0;
    var clip = mul(float4(position, 1.0), camera.view_proj);
    clip.z = 0.0;
    return clip;
}
