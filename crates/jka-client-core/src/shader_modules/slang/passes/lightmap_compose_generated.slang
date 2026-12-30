// lightmap_compose. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint4 textureLoad(Texture2D<uint4> tex, int2 p, int mip) { return tex.Load(int3(p, mip)); }
uint2 textureDimensions(Texture2D<uint4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
uint2 textureDimensions(RWTexture2D<float4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
#include "djk_shared/materials__textureStore_876cfb7bae40.slang"
#include "djk_shared/interface__SkyEnvironment_66e9ff1fee45.slang"
#include "djk_shared/weather_light.slang"

struct Settings {
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    uint4 baked_sun_debug_mode;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
};

struct VertexOut {
    float4 baked_sun_fit;
    float3 world_normal;
};

struct Parameters {
    float4 fit;
    float4 radiance_strength;
    float4 adjust;
    float4 curve;
    float4 sun;
    float4 direction_strength;
    float4 smoothing;
    float4 sky;
    float4 moon;
    float4 gain;
    float4 authored_ambient;
    float4 authored_minlight;
    WeatherLight weather_light; // hue 0: off, or this page has no sky share
};

static const float PI = 3.141592653589793;

static const float CUBEUV_R0 = 1.0;

static const float CUBEUV_M0 = -2.0;

static const float CUBEUV_R1 = 0.8;

static const float CUBEUV_M1 = -1.0;

static const float CUBEUV_R4 = 0.4;

static const float CUBEUV_M4 = 2.0;

static const float CUBEUV_R5 = 0.305;

static const float CUBEUV_M5 = 3.0;

static const float CUBEUV_R6 = 0.21;

static const float CUBEUV_M6 = 4.0;

static const float CUBEUV_MIN_MIP_LEVEL = 4.0;

static const float CUBEUV_MIN_TILE_SIZE = 16.0;

static Settings lighting_settings = (Settings)0;

[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);

[[vk::binding(1, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> corrected : register(u1, space0);

[[vk::binding(2, 0)]] ConstantBuffer<Parameters> parameters : register(b2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> sun_flux : register(t3, space0);

[[vk::binding(4, 0)]] Texture2DArray<float4> baked_local_texture : register(t4, space0);

[[vk::binding(5, 0)]] StructuredBuffer<float4> local_colors : register(t5, space0);

uint djk_length_local_colors() { uint n, stride; local_colors.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] Texture2D<uint4> charts : register(t6, space0);

[[vk::binding(7, 0)]] [[vk::image_format("rgba8")]] RWTexture2D<float4> sun_aux : register(u7, space0);

[[vk::binding(8, 0)]] Texture2D<uint4> sky_normals : register(t8, space0);

[[vk::binding(9, 0)]] Texture2D<float4> sky_atlas : register(t9, space0);

[[vk::binding(10, 0)]] SamplerState sky_atlas_sampler : register(s10, space0);

[[vk::binding(11, 0)]] ConstantBuffer<SkyEnvironment> sky_environment : register(b11, space0);

[[vk::binding(12, 0)]] Texture2D<float4> sky_transport : register(t12, space0);

// Weather light's sky share (r) and receiver normal (gba), at the authored page size.
[[vk::binding(13, 0)]] Texture2D<float4> weather_light_share : register(t13, space0);

// r_ponlaiMapGrade (map_grade.rs): Ponlai's display grade, as the water takes it.
#include "djk_shared/tw_water_grade.slang"
[[vk::binding(14, 0)]] ConstantBuffer<DjkWaterGrade> water_grade : register(b14, space0);
[[vk::binding(15, 0)]] Texture3D<float4> water_grade_lut : register(t15, space0);
#include "djk_shared/map_grade.slang"

float cube_uv_face(float3 direction);

float2 cube_uv_face_uv(float3 direction, float face);

float cube_uv_roughness_to_mip(float roughness);

float2 cube_uv_texel(float3 direction, float mip_int_in, float max_mip);
#include "djk_shared/materials__cube_uv_bilinear_rgba_9ca93ad19d00.slang"

float baked_luminance(float3 rgb);

float3 baked_indirect_tone(float3 rgb);

float3 baked_file_to_linear(float3 rgb);

float3 baked_linear_to_file(float3 rgb);

float3 subtract_authored_baked_sun(float3 lightmap, float flux, VertexOut input);

float4 source_luxel(int2 at);

float cubic_weight(float d, float mode);

uint chart_at(int2 at);

float2 sample_sky_transport(float2 at);

float3 sample_local_chart(float2 uv, int layer);

float4 filtered_source(float2 at);

float4 raw_bilinear(float2 at);

float3 signal_hue(float h);

float3 lightmap_signal(uint which, uint2 id, float2 at, float4 base, uint2 dims);

float3 sample_baked_local(float2 uv, int layer);

float3 vanilla_sky_gain(float3 _normal, float3 toward_sun, float sky_open, float strength, bool isolate, float4 calibration);

float sky_transport_daylight_share(float2 response);

float3 sky_gain_calibrated(float3 full, float3 neutral, float now_y, float4 params);

float3 sky_octahedral_decode(float2 e);

float3 sky_world_gain(int2 at);


float cube_uv_face(float3 direction) {
let a = abs(direction);
    if (a.x > a.z) {
        if (a.x > a.y) {
            return djk_select(3.0, 0.0, direction.x > 0.0);
        }
        return djk_select(4.0, 1.0, direction.y > 0.0);
    }
    if (a.z > a.y) {
        return djk_select(5.0, 2.0, direction.z > 0.0);
    }
    return djk_select(4.0, 1.0, direction.y > 0.0);
}


float2 cube_uv_face_uv(float3 direction, float face) {
float2 uv = (float2)0;
    if (face == 0.0) {
        uv = float2(direction.z, direction.y) / abs(direction.x);
    } else if (face == 1.0) {
        uv = float2(-direction.x, -direction.z) / abs(direction.y);
    } else if (face == 2.0) {
        uv = float2(-direction.x, direction.y) / abs(direction.z);
    } else if (face == 3.0) {
        uv = float2(-direction.z, direction.y) / abs(direction.x);
    } else if (face == 4.0) {
        uv = float2(-direction.x, direction.z) / abs(direction.y);
    } else {
        uv = float2(direction.x, direction.y) / abs(direction.z);
    }
    return 0.5 * (uv + 1.0);
}


float cube_uv_roughness_to_mip(float roughness) {
if (roughness >= CUBEUV_R1) {
        return (CUBEUV_R0 - roughness) * (CUBEUV_M1 - CUBEUV_M0) / (CUBEUV_R0 - CUBEUV_R1) + CUBEUV_M0;
    } else if (roughness >= CUBEUV_R4) {
        return (CUBEUV_R1 - roughness) * (CUBEUV_M4 - CUBEUV_M1) / (CUBEUV_R1 - CUBEUV_R4) + CUBEUV_M1;
    } else if (roughness >= CUBEUV_R5) {
        return (CUBEUV_R4 - roughness) * (CUBEUV_M5 - CUBEUV_M4) / (CUBEUV_R4 - CUBEUV_R5) + CUBEUV_M4;
    } else if (roughness >= CUBEUV_R6) {
        return (CUBEUV_R5 - roughness) * (CUBEUV_M6 - CUBEUV_M5) / (CUBEUV_R5 - CUBEUV_R6) + CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}


float2 cube_uv_texel(float3 direction, float mip_int_in, float max_mip) {
var face = cube_uv_face(direction);
    let filter_int = max(CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = cube_uv_face_uv(direction, face) * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}


float4 cube_uv_bilinear_rgba(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
let uv = cube_uv_texel(direction, mip_int, max_mip) * texel_size;
    return textureSampleLevel(atlas, atlas_sampler, uv, 0.0);
}


float3 env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
return env_radiance_and_clear(atlas, atlas_sampler, env, direction, roughness).rgb;
}


float4 env_radiance_and_clear(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
let mip = clamp(cube_uv_roughness_to_mip(roughness), CUBEUV_M0, env.max_mip);
    let mip_f = frac(mip);
    let mip_int = floor(mip);
    let color0 = cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int);
    if (mip_f == 0.0) {
        return color0;
    }
    let color1 = cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int + 1.0);
    return lerp(color0, color1, mip_f);
}


float3 env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 normal) {
return env_radiance(atlas, atlas_sampler, env, normal, 1.0) * PI;
}


float baked_luminance(float3 rgb) {
return dot(rgb,float3(0.2126,0.7152,0.0722));
}


float3 baked_indirect_tone(float3 rgb) {
let intensity = lighting_settings.baked_indirect_adjust.x;
    let saturation = lighting_settings.baked_indirect_adjust.y;
    let luminance = max(baked_luminance(rgb), 0.0);
    var curve_gain = 1.0;
    let power = lighting_settings.baked_indirect_curve.x;
    if ((power > 1.0001)) {
        
        
        
        let low_light_gain = pow(clamp(luminance, 0.0, 1.0), power - 1.0);
        let highlight_weight = smoothstep(0.35, 0.85, luminance) *
            lighting_settings.baked_indirect_curve.y;
        curve_gain = lerp(low_light_gain, 1.0, highlight_weight);
    }
    let gray = float3(luminance);
    return max(lerp(gray, rgb, saturation) * (intensity * curve_gain), float3(0.0));
}


float3 baked_file_to_linear(float3 rgb) {
return djk_select(rgb / 12.92, pow((rgb + float3(0.055)) / 1.055, float3(2.4)), rgb > float3(0.04045));
}


float3 baked_linear_to_file(float3 rgb) {
return djk_select(rgb * 12.92, 1.055 * pow(max(rgb, float3(0.0)), float3(1.0 / 2.4)) - 0.055, rgb > float3(0.0031308));
}


float3 subtract_authored_baked_sun(float3 lightmap, float flux, VertexOut input) {
let fit = input.baked_sun_fit;
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    if ((strength > 0.0 && flux > 0.0)) {
        var encoded = lightmap;
        if ((fit.w > 0.0)) { encoded = baked_linear_to_file(encoded); }
        let compensated = encoded * abs(fit.w);
        let maximum = max(max(compensated.r, compensated.g), compensated.b);
        
        
        var raw_gamma = compensated * 255.0;
        if ((fit.x > 0.0)) {
            let raw_maximum = -fit.x * log(max(1.0 - min(maximum, 254.5 / 255.0), 0.5 / 255.0));
            raw_gamma = compensated / max(maximum, 0.00001) * raw_maximum;
        }
        let raw = pow(max(raw_gamma / 255.0, float3(0.0)), float3(fit.y)) * 255.0;
        let direct = lighting_settings.baked_sun_radiance.rgb * (255.0 * flux * strength);
        let residual = max(raw - direct, float3(0.0));
        let gamma_residual = pow(residual / 255.0, float3(1.0 / fit.y)) * 255.0;
        let peak = max(max(gamma_residual.r, gamma_residual.g), gamma_residual.b);
        encoded = gamma_residual / max(peak, 255.0) / abs(fit.w);
        if ((fit.x > 0.0)) {
            encoded = gamma_residual / max(peak, 0.00001) * (1.0 - exp(-peak / fit.x)) / abs(fit.w);
        }
        if ((fit.w > 0.0)) { encoded = baked_file_to_linear(encoded); }
        remaining = min(lightmap, max(encoded, float3(0.0)));
    }
    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if ((debug_mode == 1u)) {
        let fraction = clamp((baked_luminance(lightmap) - baked_luminance(remaining)) / max(baked_luminance(lightmap), 0.001), 0.0, 1.0);
        return float3(fraction, fraction * 0.16, 0.0);
    }
    if ((debug_mode == 2u)) {
        let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.baked_sun_direction_strength.xyz)), 0.001);
        let visibility = clamp(flux / facing, 0.0, 1.0);
        return lerp(float3(1.0, 0.03, 0.02), float3(0.02, 1.0, 0.03), visibility);
    }
    return remaining;
}


float4 source_luxel(int2 at) {
let source_at=clamp(at,int2(0),int2(textureDimensions(source))-1);
    let texel=textureLoad(source,source_at,0);
    VertexOut input = (VertexOut)0; input.baked_sun_fit=parameters.fit;input.world_normal=float3(0.0,1.0,0.0);
    var rgb=texel.rgb;
    if (parameters.fit.z==4.0) {
        rgb=subtract_authored_baked_sun(rgb,texel.a,input);
    }
    return float4(rgb,texel.a);
}


float cubic_weight(float d, float mode) {
let x=abs(d);
    if (mode > 1.5) {
        
        if (x < 1.0) { return (4.0-6.0*x*x+3.0*x*x*x)/6.0; }
        if (x < 2.0) { let t=2.0-x; return t*t*t/6.0; }
    } else {
        
        if (x < 1.0) { return 1.0-2.5*x*x+1.5*x*x*x; }
        if (x < 2.0) { return 2.0-4.0*x+2.5*x*x-0.5*x*x*x; }
    }
    return 0.0;
}


uint chart_at(int2 at) {
if (parameters.smoothing.z < 0.5) { return 0u; }
    return textureLoad(charts,clamp(at,int2(0),int2(textureDimensions(charts))-1),0).r;
}


float2 sample_sky_transport(float2 at) {
let p=int2(floor(at));
    let f=frac(at);
    let owner=chart_at(p+djk_select(int2(0),int2(1),f>=float2(0.5)));
    let size=int2(textureDimensions(sky_transport))-1;
    var response=float2(0.0);
    var weights=0.0;
    for (var y=0; y<2; y+=1) {
        for (var x=0; x<2; x+=1) {
            let tap=clamp(p+int2(x,y),int2(0),size);
            if (owner!=0u && chart_at(tap)!=owner) { continue; }
            let value=textureLoad(sky_transport,tap,0).rg;
            if (any(value<float2(0.0))) { continue; }
            let w=djk_select(1.0-f.x,f.x,x==1)*djk_select(1.0-f.y,f.y,y==1);
            response+=value*w;
            weights+=w;
        }
    }
    if (weights<1e-5) { return float2(-1.0); }
    return response/weights;
}


float3 sample_local_chart(float2 uv, int layer) {
let dims=int2(textureDimensions(baked_local_texture));
    if (any(dims!=int2(textureDimensions(charts)))) { return sample_baked_local(uv,layer); }
    let at=uv*float2(dims)-0.5;
    let p=int2(floor(at));
    let f=frac(at);
    let nearest=clamp(p+djk_select(int2(0),int2(1),f>=float2(0.5)),int2(0),dims-1);
    let owner=textureLoad(charts,nearest,0).r;
    var total=float3(0.0);
    var weights=0.0;
    for (var y=0; y<2; y+=1) {
        for (var x=0; x<2; x+=1) {
            let tap=clamp(p+int2(x,y),int2(0),dims-1);
            if (owner!=0u && textureLoad(charts,tap,0).r!=owner) { continue; }
            let w=djk_select(1.0-f.x,f.x,x==1)*djk_select(1.0-f.y,f.y,y==1);
            total+=max(textureLoad(baked_local_texture,tap,layer,0).rgb,float3(0.0))*w;
            weights+=w;
        }
    }
    if (weights<1e-5) { return max(textureLoad(baked_local_texture,nearest,layer,0).rgb,float3(0.0)); }
    return total/weights;
}


float4 filtered_source(float2 at) {
let p=int2(floor(at));
    let f=frac(at);
    let c00=source_luxel(p);
    let c10=source_luxel(p+int2(1,0));
    let c01=source_luxel(p+int2(0,1));
    let c11=source_luxel(p+int2(1,1));
    let bilinear=lerp(lerp(c00,c10,f.x),lerp(c01,c11,f.x),f.y);
    if (parameters.smoothing.x < 0.5) { return bilinear; }
    
    
    
    let nearest=p+djk_select(int2(0),int2(1),f>=float2(0.5));
    let owner=chart_at(nearest);
    var value=float4(0.0);
    var weights=0.0;
    var lo=float4(1e30);
    var hi=float4(-1e30);
    for (var y=0; y<4; y+=1) {
        for (var x=0; x<4; x+=1) {
            let offset=int2(x-1,y-1);
            if (owner != 0u && chart_at(p+offset) != owner) { continue; }
            let luxel=source_luxel(p+offset);
            let weight=cubic_weight(f.x-float(offset.x),parameters.smoothing.x)
                       *cubic_weight(f.y-float(offset.y),parameters.smoothing.x);
            value+=luxel*weight;
            weights+=weight;
            
            if (all(offset>=int2(0)) && all(offset<=int2(1))) { lo=min(lo,luxel); hi=max(hi,luxel); }
        }
    }
    if (weights <= 1e-4) { return source_luxel(nearest); }
    return clamp(value/weights,lo,hi);
}


float4 raw_bilinear(float2 at) {
let p=int2(floor(at));
    let f=frac(at);
    let size=int2(textureDimensions(source))-1;
    let a=textureLoad(source,clamp(p,int2(0),size),0);
    let b=textureLoad(source,clamp(p+int2(1,0),int2(0),size),0);
    let c=textureLoad(source,clamp(p+int2(0,1),int2(0),size),0);
    let d=textureLoad(source,clamp(p+int2(1,1),int2(0),size),0);
    return lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y);
}


float3 signal_hue(float h) {
return clamp(abs(frac(h+float3(0.0,2.0/3.0,1.0/3.0))*6.0-3.0)-1.0,float3(0.0),float3(1.0));
}


float3 lightmap_signal(uint which, uint2 id, float2 at, float4 base, uint2 dims) {
if (which==1u) { return raw_bilinear(at).rgb; }
    if (which==2u) { return baked_indirect_tone(base.rgb); }
    if (which==3u) { return float3(raw_bilinear(at).a); }
    if (which>=12u) {
        
        
        let packed=textureLoad(sky_normals,int2(id),0).r;
        if (which==12u) { return sky_world_gain(int2(id)); }
        if ((packed & 0x80000000u)==0u) { return float3(1.0,0.0,1.0); }
        if (which==13u) {
            if (parameters.sun.w<=0.0) { return float3(0.0,0.0,1.0); }
            let incident=max(textureLoad(sun_flux,int2(id),0).r,0.0);
            let cosine=max(textureLoad(sun_flux,int2(id)+int2(0,int(dims.y)),0).r,0.0);
            return float3(clamp(incident/max(cosine,1e-5),0.0,1.0));
        }
        return float3(float(packed&63u)/63.0);
    }
    if (which>=9u) {
        if (parameters.smoothing.w<1.5) { return float3(1.0,0.0,1.0); }
        let response=sample_sky_transport(at);
        if (any(response<float2(0.0))) { return float3(1.0,0.0,1.0); }
        var value=response.x;
        if (which==10u) { value=response.y; }
        if (which==11u) { value=response.x+response.y; }
        
        
        return float3(sqrt(clamp(value,0.0,1.0)));
    }
    
    if (parameters.sun.w<=0.0) { return float3(1.0,0.0,1.0); }
    let at_flux=int2(id);
    let layer_a=textureLoad(sun_flux,at_flux,0).r;
    let layer_b=textureLoad(sun_flux,at_flux+int2(0,int(dims.y)),0).r;
    if (which==4u) { return float3(max(layer_a,0.0)); }
    if (which==5u) { return float3(max(layer_b,0.0)); }
    if (which==6u) {
        if (layer_b<=0.001) { return float3(0.02,0.05,0.6); }
        return lerp(float3(1.0,0.03,0.02),float3(0.02,1.0,0.03),clamp(layer_a/layer_b,0.0,1.0));
    }
    if (layer_a<=0.0 && layer_b<=0.0) { return float3(0.0); }
    
    int2 offsets[4] = {int2(1,0),int2(-1,0),int2(0,1),int2(0,-1)};
    var edge=false;
    for (var i=0; i<4; i+=1) {
        let n=clamp(at_flux+offsets[i],int2(0),int2(dims)-1);
        let other=textureLoad(sun_flux,n+int2(0,int(dims.y)),0).r;
        if (other>0.0 && abs(other-layer_b)>1e-5) { edge=true; }
    }
    var color=signal_hue(layer_a)*0.75+0.1;
    if (which==8u) { color=lerp(float3(0.08),float3(1.0,0.75,0.1),clamp(layer_a,0.0,1.0)); }
    return djk_select(color,float3(1.0),edge);
}


float3 sample_baked_local(float2 uv, int layer) {
let dims = int2(textureDimensions(baked_local_texture));
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(baked_local_texture, clamp(p,int2(0),dims-1),layer,0).rgb;
    let b = textureLoad(baked_local_texture, clamp(p+int2(1,0),int2(0),dims-1),layer,0).rgb;
    let c = textureLoad(baked_local_texture, clamp(p+int2(0,1),int2(0),dims-1),layer,0).rgb;
    let d = textureLoad(baked_local_texture, clamp(p+int2(1,1),int2(0),dims-1),layer,0).rgb;
    return max(lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y),float3(0.0));
}
#include "djk_shared/interface__vanilla_sky_gain_b67afca62c8f.slang"


float3 sky_octahedral_decode(float2 e) {
var n=float3(e.x,e.y,1.0-abs(e.x)-abs(e.y));
    let t=max(-n.z,0.0);
    n.x+=djk_select(t,-t,n.x>=0.0);
    n.y+=djk_select(t,-t,n.y>=0.0);
    return normalize(n);
}


float3 cached_sky_diffuse(int2 at) {
    if (parameters.sky.y<0.5 || parameters.sky.y>1.5 || parameters.sky.x<=0.0) { return float3(0.0); }
    let packed=textureLoad(sky_normals,at,0).r;
    if ((packed & 0x80000000u)==0u) { return float3(0.0); }
    let e=float2(float((packed>>11u)&1023u),float((packed>>21u)&1023u))/1023.0*2.0-1.0;
    let n=sky_octahedral_decode(e);
    let visibility=float(packed&63u)/63.0;
    if (visibility<=0.0) { return float3(0.0); }
    let t=normalize(cross(n,abs(n.y)>0.9 ? float3(1,0,0) : float3(0,1,0)));
    let b=cross(n,t);
    float3 sum=float3(0.0);
    float count=0.0;
    for (uint i=0u;i<16u;i+=1u) {
        let u=(float(i)+0.5)/16.0;
        let phi=float(i)*2.39996323;
        let d=sqrt(u)*(cos(phi)*t+sin(phi)*b)+sqrt(1.0-u)*n;
        if (d.y>0.0) {
            sum+=max(env_radiance(sky_atlas,sky_atlas_sampler,sky_environment,d,0.0),float3(0.0));
            count+=1.0;
        }
    }
    return sum/max(count,1.0)*visibility*parameters.sky.x*0.5;
}
// Live's sky at a lamp page's UV, filtered as the surface shader samples it.
float3 live_sky_diffuse(float2 uv) {
    let dims=int2(textureDimensions(sky_normals));
    let at=uv*float2(dims)-0.5;
    let p=int2(floor(at));
    let f=frac(at);
    var total=float3(0.0);
    for (var y=0; y<2; y+=1) {
        for (var x=0; x<2; x+=1) {
            let w=djk_select(1.0-f.x,f.x,x==1)*djk_select(1.0-f.y,f.y,y==1);
            if (w>0.0) { total+=cached_sky_diffuse(clamp(p+int2(x,y),int2(0),dims-1))*w; }
        }
    }
    return total;
}
float3 sky_world_gain(int2 at) {
if (parameters.sky.y<0.5) { return float3(1.0); }
    let packed=textureLoad(sky_normals,at,0).r;
    if ((packed & 0x80000000u)==0u) { return float3(1.0); }
    let e=float2(float((packed>>11u)&1023u),float((packed>>21u)&1023u))/1023.0*2.0-1.0;
    let n=sky_octahedral_decode(e);
    let ambient_visibility=float(packed&63u)/63.0;
    if (parameters.sky.y>1.5) {
        return vanilla_sky_gain(n,parameters.moon.xyz,ambient_visibility,parameters.sky.x,
            parameters.smoothing.w > 0.5,parameters.gain);
    }
    
    
    
    
    
    
    var direct_visibility=0.0;
    if (parameters.sun.w>0.0) {
        let incident=max(textureLoad(sun_flux,at,0).r,0.0);
        let cosine=max(textureLoad(sun_flux,at+int2(0,int(textureDimensions(sun_flux).y/2u)),0).r,0.0);
        direct_visibility=clamp(incident/max(cosine,1e-5),0.0,1.0);
    }
    let ambient=env_irradiance(sky_atlas,sky_atlas_sampler,sky_environment,n)/3.14159265*ambient_visibility;
    
    
    let moon_active=parameters.sky.w>0.5;
    let direction=djk_select(sky_environment.light_direction,parameters.moon.xyz,moon_active);
    let color=djk_select(sky_environment.light_color,float3(0.70,0.82,1.0),moon_active);
    let intensity=djk_select(sky_environment.light_intensity,parameters.moon.w,moon_active);
    let incidence=max(dot(n,direction),0.0);
    let direct=color*intensity*incidence*direct_visibility;
    let now_y=djk_select(direction.y,-1.0,moon_active);
    let full_gain=sky_gain_calibrated(clamp(ambient*0.5+direct*0.2,float3(parameters.gain.w > 0.5 ? 0.0 : 0.03),float3(4.0)),float3(1.0),now_y,parameters.gain);
    var weight=1.0;
    if (parameters.smoothing.w>0.5) {
        
        
        var response=float2(ambient_visibility,0.0);
        if (parameters.smoothing.w>1.5) {
            let uv=(float2(at)+0.5)/float2(textureDimensions(sky_normals));
            let transported=sample_sky_transport(uv*float2(textureDimensions(sky_transport))-0.5);
            if (all(transported>=float2(0.0))) { response=transported; }
        }
        weight=sky_transport_daylight_share(response);
    }
    return lerp(float3(1.0),full_gain,parameters.sky.x*weight);
}


float4 weather_light_page(uint2 at, uint2 dims) {
    return textureSampleLevel(weather_light_share, sky_atlas_sampler, (float2(at)+0.5)/float2(dims), 0.0);
}

// mode.w: the daylight share is traced.
float map_grade_share(uint2 at, uint2 dims) {
    return water_grade.mode.w > 0.5 ? weather_light_page(at, dims).r : 1.0;
}

// The lamps' fine tiles hold ungraded light: how much the graded sum brightens per
// unit of lamp light around this texel. A shadow edge crosses from less lamp light to
// more, so this is a slope over that range, not the ratio at one point.
float lamp_grade_slope(float3 total, float3 lamp, float share) {
    let reach=max(0.25*lamp,float3(0.02));
    let low=max(total-reach,float3(0.0));
    let high=total+reach;
    let shown=map_graded_daylight(high,share,sky_atlas_sampler)-map_graded_daylight(low,share,sky_atlas_sampler);
    return clamp(baked_luminance(shown)/baked_luminance(high-low),0.0,8.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
// Live with a lamp page denser than its sky receivers runs once per page:
    // -2 writes the sky (sun_aux), -3 the lamps. -1 writes both at one size.
    let sky_stage=parameters.authored_ambient.w < -1.5 && parameters.authored_ambient.w > -2.5;
    let lamp_stage=parameters.authored_ambient.w < -2.5;
    var dims=textureDimensions(corrected);
    if (sky_stage) { dims=textureDimensions(sun_aux); }
    if (any(id.xy>=dims)) {return;}
    lighting_settings.baked_sun_direction_strength=float4(0.0,1.0,0.0,parameters.radiance_strength.w);
    lighting_settings.baked_sun_radiance=float4(parameters.radiance_strength.rgb,1.0);
    lighting_settings.baked_sun_debug_mode=uint4(0u);
    lighting_settings.baked_indirect_adjust=parameters.adjust;
    lighting_settings.baked_indirect_curve=parameters.curve;
    
    let at=(float2(id.xy)+0.5)*float2(textureDimensions(source))/float2(dims)-0.5;
    let base=filtered_source(at);
    if (parameters.authored_ambient.w < -0.5 && parameters.smoothing.y == 0.0) {
        let lamp_uv=(float2(id.xy)+0.5)/float2(dims);
        // Ungraded lamps do not depend on the sky.
        var diffuse=float3(0.0);
        if (!lamp_stage) { diffuse=cached_sky_diffuse(int2(id.xy)); }
        else if (water_grade.mode.x>0.5) { diffuse=live_sky_diffuse(lamp_uv); }
        if (weather_light_active(parameters.weather_light)) { diffuse=weather_light_baked(parameters.weather_light,diffuse,weather_light_page(id.xy,dims).r,float3(0.0)); }
        // The map grade: the live shader adds the graded ambient, this page and the lamps, so each
        // holds what it adds to the graded sum. It reads this page only with sky light on; without,
        // the lamps hold all of it.
        let graded=water_grade.mode.x>0.5;
        let ambient=parameters.authored_ambient.rgb;
        let shade=ambient+diffuse;
        var shown=float3(0.0);
        var share=1.0;
        if (graded) {
            share=map_grade_share(id.xy,dims);
            shown=map_graded_light(ambient,sky_atlas_sampler);
            diffuse=max(map_graded_daylight(shade,share,sky_atlas_sampler)-shown,float3(0.0));
            if (parameters.sky.x>0.0) { shown+=diffuse; }
        }
        let packed=diffuse/(float3(1.0)+diffuse);
        if (!lamp_stage) { textureStore(sun_aux,int2(id.xy),float4(0.5,packed)); }
        if (sky_stage) { return; }
        // Live reads this page for the traced map lamps only. Alpha: their fine tiles' grade.
        var lamps=base;
        if (parameters.curve.z>0.0) {
            lamps=float4(0.0,0.0,0.0,1.0);
            for (var i=0u;i<uint(parameters.curve.z);i+=1u) { lamps+=float4(local_colors[i].rgb*sample_local_chart(lamp_uv,int(i)),0.0); }
            if (graded) {
                let total=shade+lamps.rgb;
                lamps=float4(max(map_graded_daylight(total,share,sky_atlas_sampler)-shown,float3(0.0)),lamp_grade_slope(total,lamps.rgb,share));
            }
        }
        textureStore(corrected,int2(id.xy),lamps);
        return;
    }
    let cached=parameters.authored_ambient.w>0.5;
    // Only the retained authored term receives the cached sky gain.
    float3 residual_gain=float3(1.0);
    if (cached) { residual_gain=sky_world_gain(int2(id.xy)); }
    var result=base;
    // The relit sun stays apart until the weather light is on the light under it.
    var relit_sun=float3(0.0);
    if (cached) { result=float4(baked_indirect_tone(base.rgb)*residual_gain,0.0); }
    if (parameters.sun.w>0.0) {
        let incident=max(textureLoad(sun_flux,int2(id.xy),0).r,0.0);
        let indirect=baked_indirect_tone(base.rgb)*residual_gain;
        if (parameters.sun.w<1.5) {
            result=float4(indirect,incident);
            relit_sun=parameters.sun.rgb*incident;
        } else {
            
            
            let facing=parameters.direction_strength.w;
            
            
            let cosine=max(textureLoad(sun_flux,int2(id.xy)+int2(0,int(dims.y)),0).r,0.0);
            let factor=max(1.0-facing*(cosine-incident),1e-5);
            result=float4(indirect*factor,clamp(parameters.curve.w*incident/factor,0.0,1.0));
        }
    }
    if (parameters.smoothing.y > 0.5) {
        textureStore(corrected,int2(id.xy),float4(lightmap_signal(uint(parameters.smoothing.y),id.xy,at,base,dims),0.0));
        return;
    }
    
    
    var local=float3(0.0);
    
    
    let keep_local=cached || parameters.smoothing.w>0.5 || parameters.sky.y>1.5;
    if (parameters.curve.z > 0.0) {
        if (parameters.sun.w <= 0.0) { result = float4(baked_indirect_tone(base.rgb)*residual_gain,0.0); }
        let uv=(float2(id.xy)+0.5)/float2(dims);
        for (var i=0u;i<uint(parameters.curve.z);i+=1u) { local += local_colors[i].rgb*sample_local_chart(uv,int(i)); }
        if (!keep_local) { result = float4(result.rgb + local, result.a); }
    }
    let explicit_sun=parameters.sun.w>0.0 && parameters.sun.w<1.5;
    float3 gain=float3(1.0);
    if (!cached) { gain=sky_world_gain(int2(id.xy)); }
    let gain_y=max(baked_luminance(gain),1e-4);
    result=float4(result.rgb*gain,result.a*djk_select(1.0,gain_y,explicit_sun));
    relit_sun*=gain;
    if (cached) { result=float4(result.rgb+cached_sky_diffuse(int2(id.xy))+parameters.authored_ambient.rgb,result.a); }
    if (weather_light_active(parameters.weather_light)) {
        let page=weather_light_page(id.xy,dims);
        result=float4(weather_light_baked(parameters.weather_light,result.rgb,page.r,page.gba*2.0-1.0),result.a);
    }
    result=float4(result.rgb+relit_sun,result.a);
    if (keep_local) { result = float4(result.rgb + local, result.a); }
    if (cached) { result=float4(max(result.rgb,parameters.authored_minlight.rgb),result.a); }
    let graded_baked=cached && water_grade.mode.x>0.5;
    var lamp_slope=1.0;
    if (water_grade.mode.x>0.5) {
        let share=map_grade_share(id.xy,dims);
        if (graded_baked && parameters.curve.z>0.0) { lamp_slope=lamp_grade_slope(result.rgb,local,share); }
        result=float4(map_graded_daylight(result.rgb,share,sky_atlas_sampler),result.a);
    }
    if (parameters.sky.z>0.5 || parameters.sky.x>0.0 || graded_baked) {
        
        
        var shadowed=0.0;
        if (explicit_sun) {
            let incident=max(textureLoad(sun_flux,int2(id.xy),0).r,0.0);
            let cosine=max(textureLoad(sun_flux,int2(id.xy)+int2(0,int(dims.y)),0).r,0.0);
            shadowed=max(cosine-incident,0.0)*gain_y;
        }
        
        
        
        
        
        var packed_gain=gain/(float3(1.0)+gain);
        // Baked relighting has no overlay gain: alpha is the fine lamp tiles' grade.
        if (cached) { packed_gain.z=lamp_slope/(1.0+lamp_slope); }
        textureStore(sun_aux,int2(id.xy),float4(clamp(shadowed*0.25,0.0,1.0),packed_gain));
    }
    textureStore(corrected,int2(id.xy),result);
}
