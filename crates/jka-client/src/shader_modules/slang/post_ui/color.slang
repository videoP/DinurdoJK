// Sources: shader_modules/ui/composite.wgsl, post/color.wgsl.
float3 encode_srgb(float3 v) {
    float3 c=clamp(v,0.0,1.0);
    return select(c>0.0031308,1.055*pow(c,1.0/2.4)-0.055,c*12.92);
}
float3 decode_srgb(float3 v) {
    return select(v>0.04045,pow((v+0.055)/1.055,2.4),v/12.92);
}
float luminance(float3 c) {return dot(c,float3(0.2126,0.7152,0.0722));}
float3 output_dither_srgb8(float3 color,float2 pixel_position) {
    const float bayer4[16]={0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5};
    uint x=uint(pixel_position.x)&3u, y=uint(pixel_position.y)&3u;
    float ordered=(bayer4[y*4u+x]+0.5)/16.0-0.5;
    float luma=clamp(luminance(clamp(color,0.0,1.0)),0.0,1.0);
    float linear_lsb=lerp(1.0/(255.0*12.92),2.275/255.0,sqrt(luma));
    return clamp(color+ordered*linear_lsb,0.0,1.0);
}
