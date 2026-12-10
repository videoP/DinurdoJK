// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4x4 unjittered_view_proj;
    float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG false
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG;

#ifndef DJK_FORCE_FOG_BLACK
#define DJK_FORCE_FOG_BLACK false
#endif
static const bool FORCE_FOG_BLACK = DJK_FORCE_FOG_BLACK;

#ifndef DJK_SPEC_ERASE_DEPTH_TOLERANCE
#define DJK_SPEC_ERASE_DEPTH_TOLERANCE 0.0
#endif
static const float SPEC_ERASE_DEPTH_TOLERANCE = DJK_SPEC_ERASE_DEPTH_TOLERANCE;

#ifndef DJK_ENABLE_SOURCE_MATERIAL
#define DJK_ENABLE_SOURCE_MATERIAL false
#endif
static const bool ENABLE_SOURCE_MATERIAL = DJK_ENABLE_SOURCE_MATERIAL;

struct BoneMatrix {
    float4 row0;
    float4 row1;
    float4 row2;
};

struct SkinDraw {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    float4 color;
    uint4 params;
    float4 classic_ambient;
    float4 classic_directed;
    float4 classic_direction;
    float4 classic_sun_directed;
    float4 classic_sun_direction;
    float4 uv_xform;
    float4 uv_cross;
    float4 spec_light;
    float4 spec_viewer;
    float4 jiggle0;
    float4 jiggle1;
    float4 jiggle2;
    float4 jiggle3;
    float4 jiggle4;
    float4 source_phong;
    float4 source_fresnel;
    float4 water_bands0;
    float4 water_bands1;
    float4 water_base;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

struct EntityLightingSettings {
    uint4 values;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
    float4 cloud_shadow_sun;
    float4 weather_sun_direction;
    float4 weather_sun_radiance;
    float4 studio_lights[128];
    float4 studio_ambient;
    float4 studio_sun;
    float4 studio_sun_direction;
    float4 sky_world[8];
};

struct SkinMotion {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    uint4 params;
};

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float2 uv : TEXCOORD2;
    [[vk::location(3)]] uint4 bone_indices : TEXCOORD3;
    [[vk::location(4)]] float4 weights : TEXCOORD4;
    [[vk::location(5)]] uint weight_count : TEXCOORD5;
    [[vk::location(6)]] uint jiggle_region : TEXCOORD6;
    [[vk::location(7)]] float jiggle_weight : TEXCOORD7;
    [[vk::location(8)]] float jiggle_coord : TEXCOORD8;
};

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float3 world_position : TEXCOORD3;
    [[vk::location(4)]] nointerpolation uint draw_index : TEXCOORD4;
    [[vk::location(5)]] float3 predator_local : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float2 predator_grid : TEXCOORD6;
};

struct SourceLighting {
    float3 diffuse;
    float3 specular;
    float3 rim;
};

struct SkinGoreMaterial {
    float3 diffuse;
    float3 reflectance;
    float perceptual_roughness;
    float roughness;
    float grazing;
};

struct PrepassVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float heat_alpha : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float disintegration_tag : TEXCOORD4;
    [[vk::location(5)]] float3 disintegration_hit : TEXCOORD5;
};

struct PrepassOut {
    [[vk::location(0)]] float linear_depth : SV_Target0;
    [[vk::location(1)]] float2 motion_vector : SV_Target1;
    [[vk::location(2)]] float4 reflection_policy : SV_Target2;
};

struct PrepassMotionVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float heat_alpha : TEXCOORD3;
    [[vk::location(4)]] float4 current_clip : TEXCOORD4;
    [[vk::location(5)]] float4 previous_clip : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float disintegration_tag : TEXCOORD6;
    [[vk::location(7)]] float3 disintegration_hit : TEXCOORD7;
};

struct WeatherSurfaceSettings {
    float4 amount_distance;
    float4 puddle;
    float4 occlusion_uv;
    uint4 occlusion_size;
    float4 look;
    float4 film_fade;
    float4 sun_direction;
    float4 sun_radiance;
    float4 wind;
    float4 wake_info;
    float4 wake_a[24];
    float4 wake_b[24];
};

static const float WEATHER_NO_COVER = -1.0e19;
static const float WEATHER_PI = 3.14159265359;

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};

static const float WEATHER_SHELTER_GAIN = 2.0;

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};

#ifndef DJK_ENABLE_MODEL_WET
#define DJK_ENABLE_MODEL_WET true
#endif
static const bool ENABLE_MODEL_WET = DJK_ENABLE_MODEL_WET;

static const float3 MODEL_WET_LUMA = float3(0.2126, 0.7152, 0.0722);

#ifndef DJK_LEGACY_ENCODED_BLEND
#define DJK_LEGACY_ENCODED_BLEND false
#endif
static const bool LEGACY_ENCODED_BLEND = DJK_LEGACY_ENCODED_BLEND;

struct ModelCelestialShadows {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
    uint4 dynamic_coverage[4];
};

struct ModelIrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};

[[vk::binding(0, 3)]] Texture2D<float4> glass_scene : register(t0, space3);
[[vk::binding(1, 3)]] SamplerState glass_sampler : register(s1, space3);
[[vk::binding(2, 3)]] Texture2D<float4> glass_depth : register(t2, space3);
[[vk::binding(4, 3)]] ConstantBuffer<GlassSettings> glass_settings : register(b4, space3);
[[vk::binding(5, 3)]] Texture2D<float4> glass_edges : register(t5, space3);
[[vk::binding(6, 3)]] Texture2D<float4> glass_mask : register(t6, space3);
[[vk::binding(7, 3)]] Texture2D<float4> glass_background_scene : register(t7, space3);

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

static const float PREDATOR_UV_SCALE = 3.0;
static const float PREDATOR_FADE_POWER = 3.5;
static const float PREDATOR_SIZE_MAX = 20.5;
static const float PREDATOR_CELL_OFFSET = 0.25;
static const float PREDATOR_RING_DENSITY = 14.0;
static const float PREDATOR_RING_WIDTH = 0.12;
static const float PREDATOR_RING_SPEED = 0.35;
static const float PREDATOR_SHIMMER_SPEED = 2.0;
static const float PREDATOR_SHIMMER_SCALE = 15.0;
static const float PREDATOR_SHIMMER_NORMAL_SCALE = 10.5;
static const float PREDATOR_SHIMMER_MIN = 0.6;
static const float PREDATOR_METAL_IN_CELL = 0.003;
static const float PREDATOR_IOR = 1.16;
static const float PREDATOR_THICKNESS = 1.6;
static const float PREDATOR_DISPERSION = 4.1;
static const float PREDATOR_ROUGHNESS = 0.3;
static const float PREDATOR_METALNESS = 0.42;
static const float PREDATOR_ENV_INTENSITY = 1.8;
static const float PREDATOR_FRESNEL_INTENSITY = 0.2;
static const float PREDATOR_CLEARCOAT = 0.07;
static const float PREDATOR_CLEARCOAT_ROUGHNESS = 0.14;
static const float PREDATOR_IRIDESCENCE = 0.21;
static const float PREDATOR_IRIDESCENCE_IOR = 1.36;
static const float PREDATOR_IRIDESCENCE_THICKNESS_MIN = 0.0;
static const float PREDATOR_IRIDESCENCE_THICKNESS_MAX = 1000.0;

static const float3 PREDATOR_CELL_COLOR = float3(0.79129794, 0.79129794, 0.79129794);
static const float3 PREDATOR_FRESNEL_COLOR = float3(0.8879231, 0.9301109, 1.0);

uint djk_levels_base_texture() { uint w, h, mipCount; base_texture.GetDimensions(0, w, h, mipCount); return mipCount; }
uint2 djk_dims_glass_edges() { uint w, h; glass_edges.GetDimensions(w, h); return uint2(w, h); }
uint2 djk_dims_glass_mask() { uint w, h; glass_mask.GetDimensions(w, h); return uint2(w, h); }
uint2 djk_dims_glass_scene() { uint w, h; glass_scene.GetDimensions(w, h); return uint2(w, h); }
uint djk_levels_glass_scene() { uint w, h, mipCount; glass_scene.GetDimensions(0, w, h, mipCount); return mipCount; }

[shader("fragment")]
float4 fs_glass(VertexOut input) : SV_Target0 {
    if (input.color.a <= -6.0) {
        return force_shockwave_shade(input.clip_position, input.uv, input.color.rgb,
            camera.view_proj, camera.camera_pos_time.xyz,
            camera.camera_forward.xyz, -input.color.a - 6.0,
            input.predator_local.y > 0.5, input.predator_local.x,
            camera.camera_pos_time.w);
    }
    if (input.color.a <= -3.0) {
        return predator_shade(input.clip_position, input.uv, input.normal, input.world_position,
            input.predator_local, predator_position_view(input.world_position),
            max(input.predator_grid, float2(1.0)), -input.color.a - 3.0,
            input.color.b,
            camera.camera_pos_time.w, base_texture.SampleLevel(base_sampler, input.uv, 0.0).rgb);
    }
    if (input.color.a < -1.5) {
        return force_refraction_shade(input.clip_position, input.uv, input.color.rgb,
            camera.view_proj, camera.camera_pos_time.xyz, -input.color.a - 2.0);
    }
    if (input.color.a < 0.0) {
        return cloak_shade(input.clip_position, camera.camera_pos_time.w);
    }
    let last_mip = float(max(djk_levels_base_texture(), 1u) - 1u);
    let tint = base_texture.SampleLevel(base_sampler, float2(0.5), last_mip).rgb;
    let brightness = dot(tint, float3(0.2126, 0.7152, 0.0722));
    let f0 = 0.04 + 0.08 * sqrt(clamp(brightness, 0.0, 1.0));
    return glass_shade(input.world_position, input.normal, input.clip_position,
        camera.view_proj, camera.camera_pos_time.xyz, camera.camera_forward.xyz,
        camera.camera_pos_time.w, tint, f0);
}

float2 glass_clamp_uv(float2 uv) {
    let pixel=0.5/float2(djk_dims_glass_scene());
    return clamp(uv,pixel,1.0-pixel);
}

float3 glass_background(float2 uv, float2 fallback, float surface_depth) {
    let safe=glass_clamp_uv(uv);
    let dims=float2(djk_dims_glass_scene());

    let position=safe*dims-0.5;
    let base=int2(floor(position)); let fraction=frac(position);
    var sum=float3(0.0); var coverage=0.0;
    for (var y=0;y<2;y+=1) { for (var x=0;x<2;x+=1) {
        let pixel=clamp(base+int2(x,y),int2(0),int2(dims)-1);
        let weight=select(x==1, fraction.x, 1.0-fraction.x)*select(y==1, fraction.y, 1.0-fraction.y);
        let depth=glass_depth.Load(int3(pixel, 0)).r;
        if (depth>surface_depth+0.5 && weight>0.0) {
            sum+=glass_scene.Load(int3(pixel, 0)).rgb*weight; coverage+=weight;
        } else if (weight>0.0 && glass_settings.highlights.w>0.5) {
            let background=glass_background_scene.Load(int3(pixel, 0));
            if (background.a>surface_depth+0.5) { sum+=background.rgb*weight; coverage+=weight; }
        }
    } }
    if (coverage>0.001) { return sum/coverage; }
    return glass_scene.SampleLevel(glass_sampler, fallback, 0.0).rgb;
}

float3 glass_blurred(float2 uv, float2 fallback, float depth, float radius) {
    let sharp=glass_background(uv,fallback,depth);
    if (radius<0.15 || glass_settings.appearance.x<=0.0) { return sharp; }
    if (djk_levels_glass_scene()<2u) { return sharp; }

    let lod=clamp(log2(max(radius,2.0)),1.0,float(djk_levels_glass_scene()-1u));
    let blur=glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(uv), lod);
    
    let blurred=blur.rgb/max(blur.a,0.0001);
    return lerp(sharp,blurred,glass_settings.appearance.x*min(radius*0.5,1.0)*clamp(blur.a*16.0,0.0,1.0));
}

bool glass_has_edges() {
    return (glass_settings.edge.x>0.0 && (glass_settings.edge.y>0.0 || glass_settings.detail.x>0.0))
        || glass_settings.rim.x>0.0 || glass_settings.appearance.w!=0.0
        || (glass_settings.environment.w>0.0 && glass_settings.optical.z>0.0);
}

float4 glass_field(float2 uv) {
    let dims=int2(djk_dims_glass_edges());
    return glass_edges.Load(int3(clamp(int2(uv*float2(dims)),int2(0),dims-1), 0));
}

float4 glass_mask_at(float2 uv) {
    let dims=int2(djk_dims_glass_mask());
    return glass_mask.Load(int3(clamp(int2(uv*float2(dims)),int2(0),dims-1), 0));
}

float glass_edge_distance(float2 uv, float2 dims) {
    let nearest=glass_field(uv);
    if (nearest.x<0.0) { return 1e6; }
    let distance=length((nearest.xy-uv)*dims);
    return select(glass_mask_at(uv).w>=0.25, distance, -distance);
}

float glass_span(float2 uv, float2 direction, float2 dims) {
    var position=uv;
    var distance=0.0;
    for (var i=0u;i<24u;i+=1u) {
        let closest=glass_field(position);
        var step=16.0;
        if (closest.x>=0.0) { step=max(length((position-closest.xy)*dims)*0.8,2.0); }
        let candidate=position+direction*step/dims;
        if (any(candidate<=float2(0.0)) || any(candidate>=float2(1.0)) || glass_mask_at(candidate).w<0.25) {
            var lo=0.0; var hi=step;
            for (var j=0u;j<5u;j+=1u) {
                let mid=(lo+hi)*0.5;
                let probe=position+direction*mid/dims;
                if (all(probe>float2(0.0)) && all(probe<float2(1.0)) && glass_mask_at(probe).w>=0.25) { lo=mid; } else { hi=mid; }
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
    if (profile==1u) { return float2(squircle,squircle_slope); }
    if (profile==2u) { return float2(1.0-circle,-circle_slope); }
    if (profile==3u) {
        let blend=x*x*(3.0-2.0*x);
        let derivative=6.0*x*(1.0-x);
        return float2(lerp(squircle,1.0-circle,blend),lerp(squircle_slope,-circle_slope,blend)+(1.0-circle-squircle)*derivative);
    }
    return float2(circle,circle_slope);
}

float4 glass_shade(float3 world, float3 world_normal, float4 fragment, float4x4 view_proj, float3 eye, float3 forward, float time, float3 authored_tint, float authored_f0) {
    let dims=float2(djk_dims_glass_scene());
    let uv=glass_clamp_uv(fragment.xy/dims);
    let clear=glass_scene.SampleLevel(glass_sampler, uv, 0.0).rgb;
    if (glass_settings.appearance.z<=0.0) { return float4(clear,1.0); }
    let v=normalize(eye-world);
    let original_n=normalize(world_normal);
    var n=select(bool3(dot(original_n,v)>=0.0), original_n, -original_n);
    let style=uint(glass_settings.effects.w+0.5);
    if (glass_settings.detail.z>0.0) {
        let axis=select(bool3(abs(n.y)>0.95), float3(1.0,0.0,0.0), float3(0.0,1.0,0.0));
        let tangent=normalize(cross(axis,n)); let bitangent=cross(n,tangent);
        let phase=time*glass_settings.detail.w;
        let p=float2(dot(world,tangent),dot(world,bitangent))*0.045;
        let warp=float2(sin(p.y+phase)*cos(p.x*0.73),sin(p.x*0.87-phase)*cos(p.y));
        n=normalize(n+(tangent*warp.x+bitangent*warp.y)*0.12*glass_settings.detail.z);
    }
    let surface_depth=max(dot(world-eye,forward),0.0);
    let background_depth=glass_depth.Load(int3(int2(fragment.xy), 0)).r;
    let gap=max(background_depth-surface_depth,0.0);
    let ray=refract(-v,n,1.0/glass_settings.optical.x);
    let exit_clip=mul(view_proj, float4(world+ray*glass_settings.optical.y,1.0));
    let exit_uv=exit_clip.xy/max(exit_clip.w,0.001)*float2(0.5,-0.5)+0.5;
    var displacement=(exit_uv-uv)*glass_settings.optical.z;
    if (style==3u) {
        let screen_n=(mul(view_proj, float4(n,0.0))).xy*float2(1.0,-1.0);
        displacement=clamp(screen_n,float2(-1.0),float2(1.0))*0.012*glass_settings.optical.z*min(gap/48.0,1.0);
    }
    var nearest=float4(-1.0);
    var edge_distance=1e6;
    var edge_direction=float2(0.0);
    var edge_t=1.0;
    if (glass_has_edges()) {
        nearest=glass_field(uv);
        if (nearest.x>=0.0) {
            let delta=(nearest.xy-uv)*dims;
            edge_distance=length(delta);
            edge_direction=delta/max(edge_distance,0.001);

            if (edge_distance<max(glass_settings.edge.x,glass_settings.rim.y+glass_settings.rim.z*3.0)+4.0) {
                let dx=float2(4.0/dims.x,0.0); let dy=float2(0.0,4.0/dims.y);
                let gradient=float2(glass_edge_distance(uv+dx,dims)-glass_edge_distance(uv-dx,dims),
                    glass_edge_distance(uv+dy,dims)-glass_edge_distance(uv-dy,dims));
                if (length(gradient)>0.001 && length(gradient)<1e5) { edge_direction=-normalize(gradient); }
            }
            edge_t=clamp(edge_distance/max(glass_settings.edge.x,0.001),0.0,1.0);
            if (edge_t<1.0 && glass_settings.edge.y>0.0) {
                let curve=glass_profile(edge_t);
                let bevel_normal=normalize(float3(edge_direction*curve.y,-1.0));
                let bevel_ray=refract(float3(0.0,0.0,1.0),bevel_normal,1.0/glass_settings.optical.x);
                let height=curve.x*glass_settings.edge.x+glass_settings.optical.y;
                displacement-=bevel_ray.xy/max(abs(bevel_ray.z),0.05)*height*glass_settings.edge.y/dims;
            }
        }
        if (glass_settings.appearance.w!=0.0) {
            let left=glass_span(uv,float2(-1.0,0.0),dims); let right=glass_span(uv,float2(1.0,0.0),dims);
            let top=glass_span(uv,float2(0.0,-1.0),dims); let bottom=glass_span(uv,float2(0.0,1.0),dims);
            let center=uv+float2(right-left,bottom-top)*0.5/dims;
            displacement+=(center-uv)*glass_settings.appearance.w*0.5;
        }
    }
    let pixels=length(displacement*dims);
    displacement*=min(1.0,glass_settings.edge.w/max(pixels,0.0001));

    let recovered_background=glass_settings.highlights.w>0.5
        && glass_background_scene.Load(int3(int2(fragment.xy), 0)).a>surface_depth+0.5;
    if (glass_settings.environment.w>0.0 && nearest.z>=0.0 && !recovered_background) {
        let foreground_distance=length((uv-nearest.zw)*dims);
        let guarded=smoothstep(0.0,max(length(displacement*dims)*(1.0+glass_settings.effects.x*glass_settings.highlights.z)+2.0,3.0),foreground_distance);
        displacement*=lerp(1.0,guarded,glass_settings.environment.w);
    }
    let screen_edge=smoothstep(0.0,0.02,min(min(uv.x,uv.y),min(1.0-uv.x,1.0-uv.y)));
    displacement*=screen_edge*smoothstep(0.0,2.0,gap);
    let sample_uv=glass_clamp_uv(uv+displacement);
    let corrected=glass_settings.effects.y*clamp(glass_settings.optical.x*2.0-2.0,0.0,1.0);
    let rough_radius=corrected*corrected*1600.0/max(surface_depth,32.0);
    let progressive=(1.0-edge_t)*glass_settings.detail.x*select(glass_settings.detail.y>0.5, abs(edge_direction.y), 1.0);
    let radius=min(glass_settings.optical.w+rough_radius+progressive,64.0);
    var transmitted=glass_blurred(sample_uv,uv,surface_depth,radius);
    if (glass_settings.effects.x>0.00001) {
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
    if (glass_settings.rim.x>0.0 && edge_distance<1e5) {
        let light=float2(cos(glass_settings.rim.w),sin(glass_settings.rim.w));
        let lobe=pow(abs(dot(edge_direction,light)),4.0);
        let rim=1.0-smoothstep(glass_settings.rim.y,glass_settings.rim.y+glass_settings.rim.z,edge_distance);
        let intensity=clamp(rim*lobe*glass_settings.rim.x,0.0,1.0);
        if (glass_settings.highlights.y<0.5) {
            let luminance=dot(result,float3(0.2126,0.7152,0.0722));
            let saturated=max(lerp(float3(luminance),result,glass_settings.highlights.x),float3(0.0));
            result=lerp(result,saturated,intensity);
        }
        result=lerp(result,float3(1.0),intensity);
    }
    return float4(lerp(clear,result,glass_settings.appearance.z),1.0);
}

float4 cloak_shade(float4 fragment, float time) {
    let dims = float2(djk_dims_glass_scene());
    let uv = fragment.xy / dims;
    let crop = exp2(floor(log2(min(dims, float2(2048.0)))));
    let start = floor((dims - crop) * 0.5);
    let stretch0 = abs(sin(time * 0.5)) * float2(0.08, 0.2);
    let stretch1 = abs(sin(time * 0.8)) * float2(0.2, 0.08);
    let uv0 = (start + (stretch0 + uv * (1.0 - 2.0 * stretch0)) * crop) / dims;
    let uv1 = (start + (stretch1 + uv * (1.0 - 2.0 * stretch1)) * crop) / dims;
    let first = glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(uv0), 0.0).rgb;
    let second = glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(uv1), 0.0).rgb;
    
    return float4((first + second) * 0.5, 1.0);
}

float4 force_refraction_shade(float4 fragment, float2 st, float3 origin, float4x4 view_proj, float3 eye, float alpha) {
    let dims = float2(djk_dims_glass_scene());
    let distance = length(origin - eye);
    var radius = 32.0;
    if (distance < 128.0) { radius = 256.0; }
    else if (distance < 256.0) { radius = 128.0; }
    else if (distance < 512.0) { radius = 64.0; }
    let clip = mul(view_proj, float4(origin, 1.0));
    let centre = (clip.xy / max(clip.w, 0.0001) * float2(0.5, -0.5) + 0.5) * dims;
    let size = min(float2(radius), dims);
    let start = clamp(floor(centre - size * 0.5), float2(0.0), dims - size);
    
    let uv = (start + float2(frac(st.x), 1.0-frac(st.y)) * size) / dims;
    let refracted = glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(uv), 0.0).rgb;
    let background = glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(fragment.xy/dims), 0.0).rgb;
    return float4(lerp(background, refracted, alpha), 1.0);
}

float4 force_shockwave_shade(float4 fragment, float2 st, float3 origin, float4x4 view_proj, float3 eye, float3 forward, float age, bool pull, float envelope, float time) {
    let dims = float2(djk_dims_glass_scene());
    let screen_uv = glass_clamp_uv(fragment.xy / dims);
    let base = glass_scene.SampleLevel(glass_sampler, screen_uv, 0.0).rgb;
    let phase = clamp(age, 0.0, 1.0);
    if (envelope <= 0.001) { discard; }
    let clip = mul(view_proj, float4(origin, 1.0));
    if (clip.w <= 0.01) { discard; }
    let centre = (clip.xy / clip.w * float2(0.5, -0.5) + 0.5) * dims;
    let delta_px = fragment.xy - centre;

    let local = (st - float2(0.5)) * 2.0;
    let radius = length(local);
    if (radius >= 0.98) { discard; }
    let pixel_radius = length(delta_px) / max(radius, 0.08);

    let band_width = clamp(2.6 / max(pixel_radius, 1.0), 0.020, 0.095);

    let theta = atan2(delta_px.y, delta_px.x);
    let wave = sin(theta * 11.0 + phase * 22.0 + time * 2.7) * 0.018
        + sin(theta * 23.0 - phase * 35.0) * 0.010;
    let front = 0.81 + wave;
    let d = radius - front;
    let crest = exp(-0.5 * pow(d / band_width, 2.0));
    let wake = exp(-0.5 * pow((radius - (front - 0.12)) / (band_width * 2.5), 2.0));
    let echo = exp(-0.5 * pow((radius - (front - 0.29)) / (band_width * 3.2), 2.0));
    let compression = exp(-0.5 * pow((radius - (front + 0.05)) / (band_width * 1.5), 2.0));

    let interior_mask = 1.0 - smoothstep(0.40, 0.84, radius);
    let inner_core = 1.0 - smoothstep(0.0, 0.15, radius);
    let eddy = sin(radius * 32.0 - phase * 25.0 + theta * 5.0)
        * sin(theta * 7.0 + radius * 17.0 + phase * 19.0);
    let interior = interior_mask * (0.75 + 0.25 * eddy) * inner_core;
    let edge_fade = 1.0 - smoothstep(0.90, 1.03, radius);
    let strength = envelope * edge_fade;

    let direction = select(pull, -1.0, 1.0);
    let normal = delta_px / max(length(delta_px), 0.001);

    let magnitude_px = clamp((crest * 62.0 + compression * 17.0 - wake * 24.0
        + echo * 8.0 + interior * 30.0) * strength, -67.0, 67.0);
    let tangent = float2(-normal.y, normal.x);
    let swirl_px = (13.0 * sin(radius * 26.0 - phase * 21.0 + theta * 4.0)
        + 8.0 * sin(theta * 9.0 + radius * 15.0 + time * 6.0))
        * interior * strength;
    var offset = (normal * (magnitude_px * direction) + tangent * swirl_px) / dims;

    let centre_depth = max(dot(origin - eye, normalize(forward)), 0.0);
    let candidate_uv = glass_clamp_uv(screen_uv + offset);
    let sample_pixel = clamp(int2(candidate_uv * dims),
        int2(0), int2(dims) - int2(1));
    let sampled_depth = glass_depth.Load(int3(sample_pixel, 0)).r;

    let visibility = smoothstep(centre_depth - 48.0, centre_depth + 2.0, sampled_depth);
    offset *= visibility;

    if ((abs(magnitude_px) + abs(swirl_px)) * visibility < 0.12
        && (crest + interior) * strength * visibility < 0.018) {
        discard;
    }
    let chromatic_px = min(4.2, (3.6 * crest + 1.3 * compression
        + 1.0 * interior) * strength * visibility);
    let chromatic = normal * chromatic_px / dims;
    let base_uv = glass_clamp_uv(screen_uv + offset);
    let red = glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(base_uv + chromatic), 0.0).r;
    let green = glass_scene.SampleLevel(glass_sampler, base_uv, 0.0).g;
    let blue = glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(base_uv - chromatic), 0.0).b;

    let highlight = (crest * 0.28 + compression * 0.13 + wake * 0.045
        + interior * (0.065 + 0.03 * eddy)) * strength * visibility;
    let tint = float3(0.010, 0.015, 0.022)
        * (crest * 0.9 + compression * 0.6 + interior * 0.28) * strength * visibility;
    let result = float3(red, green, blue) * (1.0 + highlight) + tint;
    return float4(result, 1.0);
}

float2 predator_mod(float2 value, float period) {
    return value - period * floor(value / period);
}

float predator_uv_mask(float2 st, float2 grid, float progress) {
    let fade_timer = progress * 1.3;
    let pos_i = st * grid * PREDATOR_UV_SCALE;
    let final_pos = predator_mod(pos_i, 2.0) - float2(1.0, 2.0);
    let pos_i2 = floor(pos_i * 0.5) / grid;
    let size = abs(clamp(pow(fade_timer + pos_i2.y, PREDATOR_FADE_POWER),
        0.0, PREDATOR_SIZE_MAX) * progress);
    return select(abs(final_pos.x + PREDATOR_CELL_OFFSET) + abs(final_pos.y) < size, 1.0, 0.0);
}

float predator_ring_mask(float3 position, float progress, float time) {
    
    let dist = length(position);
    let phase = dist * PREDATOR_RING_DENSITY - time * PREDATOR_RING_SPEED;
    let rings = abs(frac(phase) - 0.5) * 2.0;
    let lines = 1.0 - smoothstep(0.0, PREDATOR_RING_WIDTH, rings);
    let reveal_radius = PREDATOR_SIZE_MAX * clamp(pow(progress * 1.3, 1.0 / PREDATOR_FADE_POWER), 0.0, 1.0);
    return lines * select(dist < reveal_radius, 1.0, 0.0);
}

float predator_mask(float2 st, float2 grid, float3 local, float3 world, float3 view, float projection, float progress, float time) {
    if (projection < 0.5) { return predator_uv_mask(st, grid, progress); }
    if (projection < 1.5) { return predator_ring_mask(local, progress, time); }
    if (projection < 2.5) { return predator_ring_mask(world, progress, time); }
    return predator_ring_mask(view, progress, time);
}

float3 predator_position_view(float3 world) {
    let relative = world - camera.camera_pos_time.xyz;
    let right = normalize(float3(camera.view_proj[0][0],
        camera.view_proj[0][1], camera.view_proj[0][2]));
    let up = normalize(float3(camera.view_proj[1][0],
        camera.view_proj[1][1], camera.view_proj[1][2]));
    let forward = normalize(camera.camera_forward.xyz);
    return float3(dot(relative, right), dot(relative, up), -dot(relative, forward));
}

float4 predator_shade(float4 fragment, float2 st, float3 normal, float3 world, float3 local, float3 view, float2 grid, float progress, float projection, float time, float3 original_color) {
    let p = clamp(progress, 0.0, 1.0);
    let grid_mask = predator_mask(st, grid, local, world, view, projection, p, time);
    let material_color = lerp(original_color, PREDATOR_CELL_COLOR, grid_mask);
    let n = normalize(normal);
    let v = normalize(camera.camera_pos_time.xyz - world);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let shimmer = clamp(pow(sin(p * PREDATOR_SHIMMER_SCALE + time * PREDATOR_SHIMMER_SPEED
        + n.y * PREDATOR_SHIMMER_NORMAL_SCALE), 2.0), PREDATOR_SHIMMER_MIN, 1.0);
    let roughness = lerp(PREDATOR_ROUGHNESS, shimmer, grid_mask);
    let metalness = lerp(PREDATOR_METALNESS, PREDATOR_METAL_IN_CELL, grid_mask);
    let glass = smoothstep(0.0, 0.08, p);
    let fresnel_mask = smoothstep(0.4, 0.85, p);
    let emissive = PREDATOR_FRESNEL_COLOR * pow(1.0 - nv, 4.0)
        * fresnel_mask * PREDATOR_FRESNEL_INTENSITY;

    let dimensions = float2(djk_dims_glass_scene());
    let screen_uv = glass_clamp_uv(fragment.xy / dimensions);
    let refracted_direction = refract(-v, n, 1.0 / PREDATOR_IOR);
    let clip = mul(camera.view_proj, float4(world + refracted_direction * PREDATOR_THICKNESS, 1.0));
    let projected_uv = float2(clip.x / max(abs(clip.w), 0.00001) * 0.5 + 0.5,
        0.5 - clip.y / max(abs(clip.w), 0.00001) * 0.5);
    let fraction = glass_clamp_uv(projected_uv);

    let channel_step = (fraction - screen_uv) * PREDATOR_DISPERSION * 0.015 * glass;
    let lod = clamp(roughness * 3.0, 0.0, float(max(djk_levels_glass_scene(), 1u) - 1u));
    let transmission_rgb = float3(
        glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(fraction + channel_step), lod).r,
        glass_scene.SampleLevel(glass_sampler, fraction, lod).g,
        glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(fraction - channel_step), lod).b
    );
    let f0 = pow((PREDATOR_IOR - 1.0) / (PREDATOR_IOR + 1.0), 2.0);
    let spec_f0 = lerp(float3(f0), material_color, metalness);
    let fresnel = spec_f0 + (float3(1.0) - spec_f0) * pow(1.0 - nv, 5.0);
    let clearcoat_f0 = pow((1.5 - 1.0) / (1.5 + 1.0), 2.0);
    let clearcoat_fresnel = clearcoat_f0 + (1.0 - clearcoat_f0) * pow(1.0 - nv, 5.0);
    let coat = PREDATOR_CLEARCOAT * clearcoat_fresnel;
    let color = lerp(material_color, transmission_rgb * (float3(1.0) - fresnel), glass)
        + (fresnel * roughness * PREDATOR_ENV_INTENSITY * glass)
        + float3(coat * PREDATOR_CLEARCOAT_ROUGHNESS) + emissive;
    return float4(color, 1.0);
}
