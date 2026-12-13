// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
#include "generated_abi.slang"
#include "sky_environment.slang"
#include "sky_gain.slang"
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
};
[[vk::binding(0,0)]] Texture2D<float4> source : register(t0, space0);
[[vk::binding(1,0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> corrected : register(u1, space0);
[[vk::binding(2,0)]] ConstantBuffer<Parameters> parameters : register(b2, space0);
[[vk::binding(3,0)]] Texture2D<float4> sun_flux : register(t3, space0);
[[vk::binding(4,0)]] Texture2DArray<float4> baked_local_texture : register(t4, space0);
[[vk::binding(5,0)]] StructuredBuffer<float4> local_colors : register(t5, space0);
[[vk::binding(6,0)]] Texture2D<uint4> charts : register(t6, space0);
float baked_luminance(float3 rgb) {return dot(rgb,float3(0.2126,0.7152,0.0722));}
float3 baked_indirect_tone(float3 rgb) {
    let intensity = parameters.adjust.x;
    let saturation = parameters.adjust.y;
    let luminance = max(baked_luminance(rgb), 0.0);
    var curve_gain = 1.0;
    let power = parameters.curve.x;
    if (power > 1.0001) {

        let low_light_gain = pow(clamp(luminance, 0.0, 1.0), power - 1.0);
        let highlight_weight = smoothstep(0.35, 0.85, luminance) *
            parameters.curve.y;
        curve_gain = lerp(low_light_gain, 1.0, highlight_weight);
    }
    let gray = float3(luminance);
    return max(lerp(gray, rgb, saturation) * (intensity * curve_gain), float3(0.0));
}

float3 baked_file_to_linear(float3 rgb) {
    return select(rgb > float3(0.04045), pow((rgb + float3(0.055)) / 1.055, float3(2.4)), rgb / 12.92);
}
float3 baked_linear_to_file(float3 rgb) {
    return select(rgb > float3(0.0031308), 1.055 * pow(max(rgb, float3(0.0)), float3(1.0 / 2.4)) - 0.055, rgb * 12.92);
}
float3 subtract_authored_baked_sun(float3 lightmap, float flux, VertexOut input) {
    let fit = input.baked_sun_fit;
    let strength = float4(0.0,1.0,0.0,parameters.radiance_strength.w).w;
    var remaining = lightmap;
    if (strength > 0.0 && flux > 0.0) {
        var encoded = lightmap;
        if (fit.w > 0.0) { encoded = baked_linear_to_file(encoded); }
        let compensated = encoded * abs(fit.w);
        let maximum = max(max(compensated.r, compensated.g), compensated.b);

        var raw_gamma = compensated * 255.0;
        if (fit.x > 0.0) {
            let raw_maximum = -fit.x * log(max(1.0 - min(maximum, 254.5 / 255.0), 0.5 / 255.0));
            raw_gamma = compensated / max(maximum, 0.00001) * raw_maximum;
        }
        let raw = pow(max(raw_gamma / 255.0, float3(0.0)), float3(fit.y)) * 255.0;
        let direct = float4(parameters.radiance_strength.rgb,1.0).rgb * (255.0 * flux * strength);
        let residual = max(raw - direct, float3(0.0));
        let gamma_residual = pow(residual / 255.0, float3(1.0 / fit.y)) * 255.0;
        let peak = max(max(gamma_residual.r, gamma_residual.g), gamma_residual.b);
        encoded = gamma_residual / max(peak, 255.0) / abs(fit.w);
        if (fit.x > 0.0) {
            encoded = gamma_residual / max(peak, 0.00001) * (1.0 - exp(-peak / fit.x)) / abs(fit.w);
        }
        if (fit.w > 0.0) { encoded = baked_file_to_linear(encoded); }
        remaining = min(lightmap, max(encoded, float3(0.0)));
    }
    let debug_mode = uint4(0u).x;
    if (debug_mode == 1u) {
        let fraction = clamp((baked_luminance(lightmap) - baked_luminance(remaining)) / max(baked_luminance(lightmap), 0.001), 0.0, 1.0);
        return float3(fraction, fraction * 0.16, 0.0);
    }
    if (debug_mode == 2u) {
        let facing = max(dot(normalize(input.world_normal), normalize(float4(0.0,1.0,0.0,parameters.radiance_strength.w).xyz)), 0.001);
        let visibility = clamp(flux / facing, 0.0, 1.0);
        return lerp(float3(1.0, 0.03, 0.02), float3(0.02, 1.0, 0.03), visibility);
    }
    return remaining;
}

float4 source_luxel(int2 at) {
    let source_at=clamp(at,int2(0),int2(djkDims(source))-1);
    let texel=source.Load(int3(source_at, 0));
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
    return charts.Load(int3(clamp(at,int2(0),int2(djkDims(charts))-1), 0)).r;
}

float2 sample_sky_transport(float2 at) {
    let p=int2(floor(at));
    let f=frac(at);
    let owner=chart_at(p+select(f>=float2(0.5), int2(1), int2(0)));
    let size=int2(djkDims(sky_transport))-1;
    var response=float2(0.0);
    var weights=0.0;
    for (int y = 0; y<2; y+=1) {
        for (int x = 0; x<2; x+=1) {
            let tap=clamp(p+int2(x,y),int2(0),size);
            if (owner!=0u && chart_at(tap)!=owner) { continue; }
            let value=sky_transport.Load(int3(tap, 0)).rg;
            if (any(value<float2(0.0))) { continue; }
            let w=select(x==1, f.x, 1.0-f.x)*select(y==1, f.y, 1.0-f.y);
            response+=value*w;
            weights+=w;
        }
    }
    if (weights<1e-5) { return float2(-1.0); }
    return response/weights;
}

float sample_local_chart(float2 uv, int layer) {
    let dims=int2(djkDims(baked_local_texture));
    if (any(dims!=int2(djkDims(charts)))) { return sample_baked_local(uv,layer); }
    let at=uv*float2(dims)-0.5;
    let p=int2(floor(at));
    let f=frac(at);
    let nearest=clamp(p+select(f>=float2(0.5), int2(1), int2(0)),int2(0),dims-1);
    let owner=charts.Load(int3(nearest, 0)).r;
    var total=0.0;
    var weights=0.0;
    for (int y = 0; y<2; y+=1) {
        for (int x = 0; x<2; x+=1) {
            let tap=clamp(p+int2(x,y),int2(0),dims-1);
            if (owner!=0u && charts.Load(int3(tap, 0)).r!=owner) { continue; }
            let w=select(x==1, f.x, 1.0-f.x)*select(y==1, f.y, 1.0-f.y);
            total+=max(baked_local_texture.Load(int4(tap, layer, 0)).r,0.0)*w;
            weights+=w;
        }
    }
    if (weights<1e-5) { return max(baked_local_texture.Load(int4(nearest, layer, 0)).r,0.0); }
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

    let nearest=p+select(f>=float2(0.5), int2(1), int2(0));
    let owner=chart_at(nearest);
    var value=float4(0.0);
    var weights=0.0;
    var lo=float4(1e30);
    var hi=float4(-1e30);
    for (int y = 0; y<4; y+=1) {
        for (int x = 0; x<4; x+=1) {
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
    let size=int2(djkDims(source))-1;
    let a=source.Load(int3(clamp(p,int2(0),size), 0));
    let b=source.Load(int3(clamp(p+int2(1,0),int2(0),size), 0));
    let c=source.Load(int3(clamp(p+int2(0,1),int2(0),size), 0));
    let d=source.Load(int3(clamp(p+int2(1,1),int2(0),size), 0));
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

        let packed=sky_normals.Load(int3(int2(id), 0)).r;
        if (which==12u) { return sky_world_gain(int2(id)); }
        if ((packed & 0x80000000u)==0u) { return float3(1.0,0.0,1.0); }
        if (which==13u) {
            if (parameters.sun.w<=0.0) { return float3(0.0,0.0,1.0); }
            let incident=max(sun_flux.Load(int3(int2(id), 0)).r,0.0);
            let cosine=max(sun_flux.Load(int3(int2(id)+int2(0,int(dims.y)), 0)).r,0.0);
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
    let layer_a=sun_flux.Load(int3(at_flux, 0)).r;
    let layer_b=sun_flux.Load(int3(at_flux+int2(0,int(dims.y)), 0)).r;
    if (which==4u) { return float3(max(layer_a,0.0)); }
    if (which==5u) { return float3(max(layer_b,0.0)); }
    if (which==6u) {
        if (layer_b<=0.001) { return float3(0.02,0.05,0.6); }
        return lerp(float3(1.0,0.03,0.02),float3(0.02,1.0,0.03),clamp(layer_a/layer_b,0.0,1.0));
    }
    if (layer_a<=0.0 && layer_b<=0.0) { return float3(0.0); }
    
    int2 offsets[4] = {int2(1,0), int2(-1,0), int2(0,1), int2(0,-1)};
    var edge=false;
    for (int i = 0; i<4; i+=1) {
        let n=clamp(at_flux+offsets[i],int2(0),int2(dims)-1);
        let other=sun_flux.Load(int3(n+int2(0,int(dims.y)), 0)).r;
        if (other>0.0 && abs(other-layer_b)>1e-5) { edge=true; }
    }
    var color=signal_hue(layer_a)*0.75+0.1;
    if (which==8u) { color=lerp(float3(0.08),float3(1.0,0.75,0.1),clamp(layer_a,0.0,1.0)); }
    return select(edge, float3(1.0), color);
}

float sample_baked_local(float2 uv, int layer) {
    let dims = int2(djkDims(baked_local_texture));
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = baked_local_texture.Load(int4(clamp(p,int2(0),dims-1), layer, 0)).r;
    let b = baked_local_texture.Load(int4(clamp(p+int2(1,0),int2(0),dims-1), layer, 0)).r;
    let c = baked_local_texture.Load(int4(clamp(p+int2(0,1),int2(0),dims-1), layer, 0)).r;
    let d = baked_local_texture.Load(int4(clamp(p+int2(1,1),int2(0),dims-1), layer, 0)).r;
    return max(lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y),0.0);
}

[[vk::binding(7,0)]] [[vk::image_format("rgba8")]] RWTexture2D<float4> sun_aux : register(u7, space0);
[[vk::binding(8,0)]] Texture2D<uint4> sky_normals : register(t8, space0);
[[vk::binding(9,0)]] Texture2D<float4> sky_atlas : register(t9, space0);
[[vk::binding(10,0)]] SamplerState sky_atlas_sampler : register(s10, space0);
[[vk::binding(11,0)]] ConstantBuffer<SkyEnvironment> sky_environment : register(b11, space0);
[[vk::binding(12,0)]] Texture2D<float4> sky_transport : register(t12, space0);
float3 sky_octahedral_decode(float2 e) {
    var n=float3(e.x,e.y,1.0-abs(e.x)-abs(e.y));
    let t=max(-n.z,0.0);
    n.x+=select(n.x>=0.0, -t, t);
    n.y+=select(n.y>=0.0, -t, t);
    return normalize(n);
}

float3 sky_world_gain(int2 at) {
    if (parameters.sky.y<0.5) { return float3(1.0); }
    let packed=sky_normals.Load(int3(at, 0)).r;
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
        let incident=max(sun_flux.Load(int3(at, 0)).r,0.0);
        let cosine=max(sun_flux.Load(int3(at+int2(0,int(djkDims(sun_flux).y/2u)), 0)).r,0.0);
        direct_visibility=clamp(incident/max(cosine,1e-5),0.0,1.0);
    }
    let ambient=env_irradiance(sky_atlas,sky_atlas_sampler,sky_environment,n)/3.14159265*ambient_visibility;

    let moon_active=parameters.sky.w>0.5;
    let direction=select(moon_active, parameters.moon.xyz, sky_environment.light_direction);
    let color=select(moon_active, float3(0.70,0.82,1.0), sky_environment.light_color);
    let intensity=select(moon_active, parameters.moon.w, sky_environment.light_intensity);
    let incidence=max(dot(n,direction),0.0);
    let direct=color*intensity*incidence*direct_visibility;
    let now_y=select(moon_active, -1.0, direction.y);
    let full_gain=sky_gain_calibrated(clamp(ambient*0.5+direct*0.2,float3(parameters.gain.w > 0.5 ? 0.0 : 0.03),float3(4.0)),float3(1.0),now_y,parameters.gain);
    var weight=1.0;
    if (parameters.smoothing.w>0.5) {

        var response=float2(ambient_visibility,0.0);
        if (parameters.smoothing.w>1.5) {
            let uv=(float2(at)+0.5)/float2(djkDims(sky_normals));
            let transported=sample_sky_transport(uv*float2(djkDims(sky_transport))-0.5);
            if (all(transported>=float2(0.0))) { response=transported; }
        }
        weight=sky_transport_daylight_share(response);
    }
    return lerp(float3(1.0),full_gain,parameters.sky.x*weight);
}

[shader("compute")] [numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    let dims=djkDims(corrected);if (any(id.xy>=dims)) {return;}

    let at=(float2(id.xy)+0.5)*float2(djkDims(source))/float2(dims)-0.5;
    let base=filtered_source(at);
    var result=base;
    if (parameters.sun.w>0.0) {
        let incident=max(sun_flux.Load(int3(int2(id.xy), 0)).r,0.0);
        let indirect=baked_indirect_tone(base.rgb);
        if (parameters.sun.w<1.5) {
            result=float4(indirect+parameters.sun.rgb*incident,incident);
        } else {

            let facing=parameters.direction_strength.w;

            let cosine=max(sun_flux.Load(int3(int2(id.xy)+int2(0,int(dims.y)), 0)).r,0.0);
            let factor=max(1.0-facing*(cosine-incident),1e-5);
            result=float4(indirect*factor,clamp(parameters.curve.w*incident/factor,0.0,1.0));
        }
    }
    if (parameters.smoothing.y > 0.5) {
        corrected[int2(id.xy)] = float4(lightmap_signal(uint(parameters.smoothing.y),id.xy,at,base,dims),0.0);
        return;
    }

    var local=float3(0.0);

    let keep_local=parameters.smoothing.w>0.5 || parameters.sky.y>1.5;
    if (parameters.curve.z > 0.0) {
        if (parameters.sun.w <= 0.0) { result = float4(baked_indirect_tone(base.rgb),0.0); }
        let uv=(float2(id.xy)+0.5)/float2(dims);
        for (uint i = 0u;i<uint(parameters.curve.z);i+=1u) { local += local_colors[i].rgb*sample_local_chart(uv,int(i)); }
        if (!keep_local) { result = float4(result.rgb + local, result.a); }
    }
    let explicit_sun=parameters.sun.w>0.0 && parameters.sun.w<1.5;
    let gain=sky_world_gain(int2(id.xy));
    let gain_y=max(baked_luminance(gain),1e-4);
    result=float4(result.rgb*gain,result.a*select(explicit_sun, gain_y, 1.0));
    if (keep_local) { result = float4(result.rgb + local, result.a); }
    if (parameters.sky.z>0.5 || parameters.sky.x>0.0) {

        var shadowed=0.0;
        if (explicit_sun) {
            let incident=max(sun_flux.Load(int3(int2(id.xy), 0)).r,0.0);
            let cosine=max(sun_flux.Load(int3(int2(id.xy)+int2(0,int(dims.y)), 0)).r,0.0);
            shadowed=max(cosine-incident,0.0)*gain_y;
        }

        let packed_gain=gain/(float3(1.0)+gain);
        sun_aux[int2(id.xy)] = float4(clamp(shadowed*0.25,0.0,1.0),packed_gain);
    }
    corrected[int2(id.xy)] = result;
}
