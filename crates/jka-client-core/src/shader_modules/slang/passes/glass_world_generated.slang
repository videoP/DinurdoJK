// glass_world. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
    float4 pbr_params0;
    float4 pbr_params1;
    float4 reflection_probe;
    float4 planar_plane;
    float4 wave_rgb;
    float4 wave_alpha;
    uint4 wave_funcs;
    float4 ocean_color;
};

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
};

struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
};

struct GlassSettings {
    float4 optical;
    float4 color;
    float4 effects;
    float4 environment;
    float4 appearance;
    float4 edge;
    float4 rim;
    float4 detail;
    float4 highlights;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);

[[vk::binding(0, 2)]] Texture2D<float4> glass_scene : register(t0, space2);

[[vk::binding(1, 2)]] SamplerState glass_sampler : register(s1, space2);

[[vk::binding(2, 2)]] Texture2D<float4> glass_depth : register(t2, space2);

[[vk::binding(4, 2)]] ConstantBuffer<GlassSettings> glass_settings : register(b4, space2);

[[vk::binding(5, 2)]] Texture2D<float4> glass_edges : register(t5, space2);

[[vk::binding(6, 2)]] Texture2D<float4> glass_mask : register(t6, space2);

[[vk::binding(7, 2)]] Texture2D<float4> glass_background_scene : register(t7, space2);

// Prefix of WeatherSurfaceUniform in weather/rain.rs. Only the transmission
// fragment reads the weather group. The geometry mask stays camera-only.
struct PaneWeather {
    float4 amount_distance;
    float4 puddle;
    float4 occlusion_uv;
    uint4 occlusion_size;
};
[[vk::binding(4, 3)]] Texture2D<float4> weather_occlusion_height : register(t4, space3);
[[vk::binding(5, 3)]] ConstantBuffer<PaneWeather> weather_surface : register(b5, space3);
#include "djk_shared/weather_column.slang"
#include "djk_shared/weather_glass.slang"

Material djk_value_material() { Material m; m.header = material.header; m.vector_s = material.vector_s; m.vector_t = material.vector_t; m.mods[0] = material.mods[0]; m.mods[1] = material.mods[1]; m.mods[2] = material.mods[2]; m.mods[3] = material.mods[3]; m.mods[4] = material.mods[4]; m.mods[5] = material.mods[5]; m.mods[6] = material.mods[6]; m.mods[7] = material.mods[7]; m.color = material.color; m.params = material.params; m.pbr_params0 = material.pbr_params0; m.pbr_params1 = material.pbr_params1; m.reflection_probe = material.reflection_probe; m.planar_plane = material.planar_plane; m.wave_rgb = material.wave_rgb; m.wave_alpha = material.wave_alpha; m.wave_funcs = material.wave_funcs; m.ocean_color = material.ocean_color; return m; }

float4 glass_mask_value(float3 world, float3 normal, float3 eye, float3 forward);

float2 glass_clamp_uv(float2 uv);

float3 glass_background(float2 uv, float2 fallback, float surface_depth);

float3 glass_blurred(float2 uv, float2 fallback, float depth, float radius);

bool glass_has_edges();

float4 glass_field(float2 uv);

float4 glass_mask_at(float2 uv);

float glass_edge_distance(float2 uv, float2 dims);

float glass_span(float2 uv, float2 direction, float2 dims);

float2 glass_profile(float t);

float4 glass_shade(float3 world, float3 world_normal, float4 fragment, float4x4 view_proj, float3 eye, float3 forward, float time, float3 authored_tint, float authored_f0);


[shader("vertex")]
VertexOut vs_main(VertexIn input) {
VertexOut djk_out = (VertexOut)0;
    djk_out.position = mul(float4(input.position,1.0), camera.view_proj);
    djk_out.world = input.position;
    djk_out.normal = input.normal;
    return djk_out;
}


[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
return glass_shade(input.world,input.normal,input.position,camera.view_proj,
        camera.camera_pos_time.xyz,camera.camera_forward.xyz,camera.camera_pos_time.w,
        material.ocean_color.rgb,material.ocean_color.a);
}


[shader("fragment")]
float4 fs_glass_mask(VertexOut input) : SV_Target0 {
return glass_mask_value(input.world,input.normal,camera.camera_pos_time.xyz,camera.camera_forward.xyz);
}


float4 glass_mask_value(float3 world, float3 normal, float3 eye, float3 forward) {
let n=djk_select(float3(0.0,0.0,1.0),normal/max(length(normal),0.0001),length(normal)>0.0001);
    var oct=n.xy/(abs(n.x)+abs(n.y)+abs(n.z));
    if ((n.z<0.0)) { oct=(1.0-abs(oct.yx))*djk_select(float2(-1.0),float2(1.0),oct>=float2(0.0)); }
    return float4(oct,clamp(dot(world-eye,forward),0.0,60000.0),1.0);
}


float2 glass_clamp_uv(float2 uv) {
let pixel=0.5/float2(textureDimensions(glass_scene));
    return clamp(uv,pixel,1.0-pixel);
}


float3 glass_background(float2 uv, float2 fallback, float surface_depth) {
let safe=glass_clamp_uv(uv);
    let dims=float2(textureDimensions(glass_scene));
    
    
    let position=safe*dims-0.5;
    let base=int2(floor(position)); let fraction=frac(position);
    var sum=float3(0.0); var coverage=0.0;
    for (var y=0;y<2;y+=1) { for (var x=0;x<2;x+=1) {
        let pixel=clamp(base+int2(x,y),int2(0),int2(dims)-1);
        let weight=djk_select(1.0-fraction.x,fraction.x,x==1)*djk_select(1.0-fraction.y,fraction.y,y==1);
        let depth=textureLoad(glass_depth,pixel,0).r;
        if ((depth>surface_depth+0.5 && weight>0.0)) {
            sum+=textureLoad(glass_scene,pixel,0).rgb*weight; coverage+=weight;
        } else if ((weight>0.0 && glass_settings.highlights.w>0.5)) {
            let background=textureLoad(glass_background_scene,pixel,0);
            if ((background.a>surface_depth+0.5)) { sum+=background.rgb*weight; coverage+=weight; }
        }
    } }
    if ((coverage>0.001)) { return sum/coverage; }
    return textureSampleLevel(glass_scene,glass_sampler,fallback,0.0).rgb;
}


float3 glass_blurred(float2 uv, float2 fallback, float depth, float radius) {
let sharp=glass_background(uv,fallback,depth);
    if ((radius<0.15 || glass_settings.appearance.x<=0.0)) { return sharp; }
    if ((textureNumLevels(glass_scene)<2u)) { return sharp; }
    
    
    let lod=clamp(log2(max(radius,2.0)),1.0,float(textureNumLevels(glass_scene)-1u));
    let blur=textureSampleLevel(glass_scene,glass_sampler,glass_clamp_uv(uv),lod);
    
    let blurred=blur.rgb/max(blur.a,0.0001);
    return lerp(sharp,blurred,glass_settings.appearance.x*min(radius*0.5,1.0)*clamp(blur.a*16.0,0.0,1.0));
}


bool glass_has_edges() {
return (glass_settings.edge.x>0.0 && (glass_settings.edge.y>0.0 || glass_settings.detail.x>0.0))
        || glass_settings.rim.x>0.0 || glass_settings.appearance.w!=0.0
        || (glass_settings.environment.w>0.0 && glass_settings.optical.z>0.0);
}


float4 glass_field(float2 uv) {
let dims=int2(textureDimensions(glass_edges));
    return textureLoad(glass_edges,clamp(int2(uv*float2(dims)),int2(0),dims-1),0);
}


float4 glass_mask_at(float2 uv) {
let dims=int2(textureDimensions(glass_mask));
    return textureLoad(glass_mask,clamp(int2(uv*float2(dims)),int2(0),dims-1),0);
}


float glass_edge_distance(float2 uv, float2 dims) {
let nearest=glass_field(uv);
    if ((nearest.x<0.0)) { return 1e6; }
    let distance=length((nearest.xy-uv)*dims);
    return djk_select(-distance,distance,glass_mask_at(uv).w>=0.25);
}


float glass_span(float2 uv, float2 direction, float2 dims) {
var position=uv;
    var distance=0.0;
    for (var i=0u;i<24u;i+=1u) {
        let closest=glass_field(position);
        var step=16.0;
        if ((closest.x>=0.0)) { step=max(length((position-closest.xy)*dims)*0.8,2.0); }
        let candidate=position+direction*step/dims;
        if ((any(candidate<=float2(0.0)) || any(candidate>=float2(1.0)) || glass_mask_at(candidate).w<0.25)) {
            var lo=0.0; var hi=step;
            for (var j=0u;j<5u;j+=1u) {
                let mid=(lo+hi)*0.5;
                let probe=position+direction*mid/dims;
                if ((all(probe>float2(0.0)) && all(probe<float2(1.0)) && glass_mask_at(probe).w>=0.25)) { lo=mid; } else { hi=mid; }
            }
            return distance+lo;
        }
        position=candidate; distance+=step;
    }
    return distance;
}


float2 glass_profile(float t) {
let x=clamp(t,0.001,0.999);
    let circle=sqrt(max(1.0-(1.0-x)*(1.0-x),0.0001));
    let circle_slope=(1.0-x)/circle;
    let quartic=max(1.0-pow(1.0-x,4.0),0.0001);
    let squircle=pow(quartic,0.25);
    let squircle_slope=pow(1.0-x,3.0)*pow(quartic,-0.75);
    let profile=uint(glass_settings.edge.z+0.5);
    if ((profile==1u)) { return float2(squircle,squircle_slope); }
    if ((profile==2u)) { return float2(1.0-circle,-circle_slope); }
    if ((profile==3u)) {
        let blend=x*x*(3.0-2.0*x);
        let derivative=6.0*x*(1.0-x);
        return float2(lerp(squircle,1.0-circle,blend),lerp(squircle_slope,-circle_slope,blend)+(1.0-circle-squircle)*derivative);
    }
    return float2(circle,circle_slope);
}


float4 glass_shade(float3 world, float3 world_normal, float4 fragment, float4x4 view_proj, float3 eye, float3 forward, float time, float3 authored_tint, float authored_f0) {
let dims=float2(textureDimensions(glass_scene));
    let uv=glass_clamp_uv(fragment.xy/dims);
    let clear=textureSampleLevel(glass_scene,glass_sampler,uv,0.0).rgb;
    if ((glass_settings.appearance.z<=0.0)) { return float4(clear,1.0); }
    let v=normalize(eye-world);
    let original_n=normalize(world_normal);
    var n=djk_select(-original_n,original_n,dot(original_n,v)>=0.0);
    let water = pane_rain(world, original_n, true);
    // Bend the existing ray before the displacement cap and foreground guard.
    if (water.w > 0.0) n = normalize(n + water.xyz * 0.24);

    let surface_depth=max(dot(world-eye,forward),0.0);
    let background_depth=textureLoad(glass_depth,int2(fragment.xy),0).r;
    let gap=max(background_depth-surface_depth,0.0);
    let ray=refract(-v,n,1.0/glass_settings.optical.x);
    let exit_clip=mul(float4(world+ray*glass_settings.optical.y,1.0), view_proj);
    let exit_uv=exit_clip.xy/max(exit_clip.w,0.001)*float2(0.5,-0.5)+0.5;
    var displacement=(exit_uv-uv)*glass_settings.optical.z;

    var nearest=float4(-1.0);
    var edge_distance=1e6;
    var edge_direction=float2(0.0);
    var edge_t=1.0;
    if ((glass_has_edges())) {
        nearest=glass_field(uv);
        if ((nearest.x>=0.0)) {
            let delta=(nearest.xy-uv)*dims;
            edge_distance=length(delta);
            edge_direction=delta/max(edge_distance,0.001);
            
            
            if ((edge_distance<max(glass_settings.edge.x,glass_settings.rim.y+glass_settings.rim.z*3.0)+4.0)) {
                let dx=float2(4.0/dims.x,0.0); let dy=float2(0.0,4.0/dims.y);
                let gradient=float2(glass_edge_distance(uv+dx,dims)-glass_edge_distance(uv-dx,dims),
                    glass_edge_distance(uv+dy,dims)-glass_edge_distance(uv-dy,dims));
                if ((length(gradient)>0.001 && length(gradient)<1e5)) { edge_direction=-normalize(gradient); }
            }
            edge_t=clamp(edge_distance/max(glass_settings.edge.x,0.001),0.0,1.0);
            if ((edge_t<1.0 && glass_settings.edge.y>0.0)) {
                let curve=glass_profile(edge_t);
                let bevel_normal=normalize(float3(edge_direction*curve.y,-1.0));
                let bevel_ray=refract(float3(0.0,0.0,1.0),bevel_normal,1.0/glass_settings.optical.x);
                let height=curve.x*glass_settings.edge.x+glass_settings.optical.y;
                displacement-=bevel_ray.xy/max(abs(bevel_ray.z),0.05)*height*glass_settings.edge.y/dims;
            }
        }
        if ((glass_settings.appearance.w!=0.0)) {
            let left=glass_span(uv,float2(-1.0,0.0),dims); let right=glass_span(uv,float2(1.0,0.0),dims);
            let top=glass_span(uv,float2(0.0,-1.0),dims); let bottom=glass_span(uv,float2(0.0,1.0),dims);
            let center=uv+float2(right-left,bottom-top)*0.5/dims;
            displacement+=(center-uv)*glass_settings.appearance.w*0.5;
        }
    }
    let pixels=length(displacement*dims);
    displacement*=min(1.0,glass_settings.edge.w/max(pixels,0.0001));
    
    
    let recovered_background=glass_settings.highlights.w>0.5
        && textureLoad(glass_background_scene,int2(fragment.xy),0).a>surface_depth+0.5;
    if ((glass_settings.environment.w>0.0 && nearest.z>=0.0 && !recovered_background)) {
        let foreground_distance=length((uv-nearest.zw)*dims);
        let guarded=smoothstep(0.0,max(length(displacement*dims)*(1.0+glass_settings.effects.x*glass_settings.highlights.z)+2.0,3.0),foreground_distance);
        displacement*=lerp(1.0,guarded,glass_settings.environment.w);
    }
    let screen_edge=smoothstep(0.0,0.02,min(min(uv.x,uv.y),min(1.0-uv.x,1.0-uv.y)));
    displacement*=screen_edge*smoothstep(0.0,2.0,gap);
    let sample_uv=glass_clamp_uv(uv+displacement);
    let corrected=glass_settings.effects.y*clamp(glass_settings.optical.x*2.0-2.0,0.0,1.0);
    let rough_radius=corrected*corrected*1600.0/max(surface_depth,32.0);
    let progressive=(1.0-edge_t)*glass_settings.detail.x*djk_select(1.0,abs(edge_direction.y),glass_settings.detail.y>0.5);
    let radius=min(glass_settings.optical.w+rough_radius+progressive,64.0);
    var transmitted=glass_blurred(sample_uv,uv,surface_depth,radius);
    if ((glass_settings.effects.x>0.00001)) {
        let dispersion=displacement*glass_settings.effects.x*glass_settings.highlights.z;
        let red=glass_blurred(sample_uv-dispersion,uv,surface_depth,radius).r;
        let blue=glass_blurred(sample_uv+dispersion,uv,surface_depth,radius).b;
        transmitted=float3(red,transmitted.g,blue);
    }
    let peak=max(max(authored_tint.r,authored_tint.g),authored_tint.b);
    let chroma=authored_tint/max(peak,0.001);
    transmitted*=lerp(float3(1.0),chroma*glass_settings.color.rgb,glass_settings.color.a);
    transmitted=lerp(transmitted,glass_settings.color.rgb,glass_settings.appearance.y);
    let physical_f0=pow((glass_settings.optical.x-1.0)/(glass_settings.optical.x+1.0),2.0);
    let f0=lerp(physical_f0,clamp(authored_f0,0.0,0.18),0.25);
    let facing=clamp(dot(n,v),0.0,1.0);
    let fresnel=clamp((f0+(1.0-f0)*pow(1.0-facing,5.0))*glass_settings.effects.z,0.0,1.0);
    var result=lerp(transmitted,max(glass_settings.environment.rgb,float3(0.08,0.10,0.12)),fresnel);
    if ((glass_settings.rim.x>0.0 && edge_distance<1e5)) {
        let light=float2(cos(glass_settings.rim.w),sin(glass_settings.rim.w));
        let lobe=pow(abs(dot(edge_direction,light)),4.0);
        let rim=1.0-smoothstep(glass_settings.rim.y,glass_settings.rim.y+glass_settings.rim.z,edge_distance);
        let intensity=clamp(rim*lobe*glass_settings.rim.x,0.0,1.0);
        if ((glass_settings.highlights.y<0.5)) {
            let luminance=dot(result,float3(0.2126,0.7152,0.0722));
            let saturated=max(lerp(float3(luminance),result,glass_settings.highlights.x),float3(0.0));
            result=lerp(result,saturated,intensity);
        }
        result=lerp(result,float3(1.0),intensity);
    }
    return float4(lerp(clear,pane_highlight(result, water),glass_settings.appearance.z),1.0);
}
