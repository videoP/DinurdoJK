// Single Layer Water for the selected live river: resolved coefficient/surface
// graph and the engine's FULL-quality water volume lighting. Copyright Epic
// Games, Inc. All Rights Reserved. See slw.rs; scene inputs are explicit.

struct RiverSlwParameters {
    float4 scattering;
    float4 absorption;
    float4 albedo;
    float4 shading;
    float4 fresnel;
    float4 refraction;
    float4 critical;
    float4 depth_bias;
};

struct RiverSlwCoefficients {
    float3 scattering;
    float3 absorption;
    float phase_g;
    float3 color_scale;
};

RiverSlwCoefficients djk_make_RiverSlwCoefficients(float3 v_scattering, float3 v_absorption, float v_phase_g, float3 v_color_scale) { RiverSlwCoefficients r = (RiverSlwCoefficients)0; r.scattering = v_scattering; r.absorption = v_absorption; r.phase_g = v_phase_g; r.color_scale = v_color_scale; return r; }

RiverSlwCoefficients river_slw_coefficients(RiverSlwParameters p, float3 river_scattering, float2 water_info_velocity, float two_sided_sign) {
    let blend=saturate(length(water_info_velocity)/p.fresnel.z);
    let front=saturate(two_sided_sign);
    let base=0.0+p.scattering.rgb*p.scattering.a;
    let river=0.0+blend*(river_scattering-0.0);
    let scattering=1.0*((base+river)/1000.0*front);
    let absorption=1.0*((1.0/p.absorption.rgb)/p.absorption.a*front);
    return djk_make_RiverSlwCoefficients(scattering,absorption,p.fresnel.y,float3(1.0));
}

float river_slw_fresnel(float n_dot_v, float exponent) {
    let base=max(abs(1.0-max(n_dot_v,0.0)),1.0e-4);
    return pow(max(base,0.0),exponent)*(1.0-0.0)+0.0;
}

struct RiverSlwSurface {
    float3 base_color;
    float metallic;
    float specular;
    float roughness;
    float opacity;
    float2 refraction;
};

RiverSlwSurface djk_make_RiverSlwSurface(float3 v_base_color, float v_metallic, float v_specular, float v_roughness, float v_opacity, float2 v_refraction) { RiverSlwSurface r = (RiverSlwSurface)0; r.base_color = v_base_color; r.metallic = v_metallic; r.specular = v_specular; r.roughness = v_roughness; r.opacity = v_opacity; r.refraction = v_refraction; return r; }

RiverSlwSurface river_slw_surface(RiverSlwParameters p, float n_dot_v, float two_sided_sign, float pixel_depth) {
    let f=river_slw_fresnel(n_dot_v,p.fresnel.x);
    let specular=lerp(p.shading.x,p.shading.y,f);
    let roughness=lerp(p.shading.z,p.shading.w,f);
    let front=saturate(two_sided_sign);
    let critical=p.critical.x-n_dot_v;
    let tir=lerp(saturate(critical/p.critical.y),0.0,front);
    let refraction=lerp(p.refraction.x,p.refraction.y,saturate(pixel_depth/p.refraction.z));
    let bottom=lerp(1.0,refraction,p.refraction.w);
    let lip=lerp(bottom,p.critical.w,1.0-saturate(critical/p.critical.z));
    return djk_make_RiverSlwSurface(p.albedo.rgb/p.albedo.w,0.0,lerp(specular,1.0,tir),roughness,lerp(0.0,1.0,tir),
    float2(lerp(lip,refraction,front),p.depth_bias.x));
}

float river_slw_ior(float specular) {
    let f0=0.08*specular;
    return 2.0/(1.0-sqrt(min(f0,0.99)))-1.0;
}

// WaterRefract; w=0 on total internal reflection.
float4 river_slw_refract(float3 v, float3 n, float eta) {
    let cos_i=dot(v,n);
    let cos_t2=1.0-eta*eta*(1.0-cos_i*cos_i);
    if (cos_t2<0.0) {return float4(reflect(-v,n),0.0);}
    let cos_t=-djk_select(-1.0,1.0,cos_i>=0.0)*sqrt(cos_t2);
    return float4((eta*cos_i+cos_t)*n-eta*v,1.0);
}

float river_slw_isotropic_phase() {
    return 1.0/(4.0*3.1415926535897932);
}

float river_slw_schlick_phase(float g, float cos_theta) {
    let k=1.55*g-0.55*g*g*g;
    let factor=1.0+k*cos_theta;
    return (1.0-k*k)/(4.0*3.1415926535897932*factor*factor);
}

float3 river_slw_env_brdf(float3 specular_color, float2 gf) {
    return specular_color*gf.x+saturate(50.0*specular_color.g)*gf.y;
}

struct RiverSlwBilateral {
    float scene_depth;
    float4 weights;
    float4 refraction_mask;
};

RiverSlwBilateral djk_make_RiverSlwBilateral(float v_scene_depth, float4 v_weights, float4 v_refraction_mask) { RiverSlwBilateral r = (RiverSlwBilateral)0; r.scene_depth = v_scene_depth; r.weights = v_weights; r.refraction_mask = v_refraction_mask; return r; }

// After the gathers (Gather order x,y,z,w = (0,1),(1,1),(1,0),(0,0)).
RiverSlwBilateral river_slw_bilateral(float2 uv_in, float2 size, float4 depth4, float4 mask4, float water_depth, float slope) {
    let uv=uv_in+(0.5/256.0)*(1.0/size);
    let fr=frac(uv*size-0.5);
    let bilinear=float4((1.0-fr.x)*fr.y,fr.x*fr.y,fr.x*(1.0-fr.y),(1.0-fr.x)*(1.0-fr.y));
    let is_water=mask4>=float4(128.0/255.0);
    let bilateral=djk_select(float4(0.0),float4(1.0),(depth4+slope)>=float4(water_depth));
    var weights=bilinear*(bilateral*djk_select(float4(0.0),float4(1.0),is_water));
    let sum=weights.x+weights.y+weights.z+weights.w;
    weights*=djk_select(0.0,1.0/sum,sum>1e-5);
    let mask=djk_select(float4(0.0),(mask4-128.0/255.0)/(127.0/255.0),is_water);
    return djk_make_RiverSlwBilateral(dot(depth4,weights),weights,mask);
}

float2 river_slw_uv_distortion(float3 view_normal, float3 view_vertex_normal, float2 refraction, float2 view_to_buffer, float4 distortion, float behind_depth, float surface_depth) {
    let uv=(view_vertex_normal.xy-view_normal.xy)*(refraction.x-1.0)*view_to_buffer;
    return river_slw_scale_distortion(uv,refraction.y,distortion,behind_depth-surface_depth);
}

// DistortionCommon.ush REFRACTION_USE_INDEX_OF_REFRACTION with the root
// node override. The view and scene copy have the same size.
float2 river_slw_ior_uv_distortion(float3 view_normal, float ior, float4 distortion, float behind_depth, float surface_depth) {
    return river_slw_scale_distortion(view_normal.xy*(ior-1.0),0.0,distortion,behind_depth-surface_depth);
}

float2 river_slw_scale_distortion(float2 uv_in, float depth_bias, float4 distortion, float depth_gap) {
    var uv=uv_in;
    uv*=distortion.zw*float2(0.00023,-0.00023)*float2(distortion.x,distortion.y*distortion.x);
    let bias=-depth_bias;
    let range=clamp(abs(bias*0.5),0.0,50.0);
    let inv_width=1.0/max(1.0,range);
    uv*=saturate(depth_gap*inv_width+bias);
    uv*=4.0;
    return uv*saturate(depth_gap*1.0/30.0);
}

struct RiverSlwVolume {
    float3 luminance;
    float3 water_to_scene;
    float3 water_to_scene_to_light;
    float3 in_scattering;
};

RiverSlwVolume djk_make_RiverSlwVolume(float3 v_luminance, float3 v_water_to_scene, float3 v_water_to_scene_to_light, float3 v_in_scattering) { RiverSlwVolume r = (RiverSlwVolume)0; r.luminance = v_luminance; r.water_to_scene = v_water_to_scene; r.water_to_scene_to_light = v_water_to_scene_to_light; r.in_scattering = v_in_scattering; return r; }

// EvaluateWaterVolumeLighting after its samples; camera above water and the
// main directional light not separated. Depths/heights in Unreal cm.
RiverSlwVolume river_slw_volume(RiverSlwCoefficients c, float water_surface_depth, float behind_depth, float3 behind_luminance, float one_over_pre_exposure, float surface_z, float behind_z, float3 camera_vector, float3 normal, float ior, float3 light_direction, float3 sun, float3 ambient, float3 env_brdf, float shadow, float3 light_function, float visibility) {
    var djk_out=djk_make_RiverSlwVolume(float3(0.0),float3(1.0),float3(1.0),float3(0.0));
    if (!(visibility>0.0)) {return djk_out;}
    let depth=max(0.0,behind_depth-water_surface_depth);
    let scattering=max(float3(0.0),c.scattering);
    let absorption=max(float3(0.0),c.absorption);
    let phase_g=clamp(c.phase_g,-1.0,1.0);
    let scale_behind=lerp(float3(1.0),max(float3(0.0),c.color_scale),saturate(depth*0.02));
    let extinction=scattering+absorption;
    let extinction_safe=max(extinction,float3(1e-5));
    var phase=0.0;
    let ray=river_slw_refract(camera_vector,normal,1.0/ior);
    if (ray.w>0.0) {phase=river_slw_schlick_phase(phase_g,dot(-light_direction,ray.xyz));}
    let to_top=max(0.0,surface_z-behind_z);
    let mean_to_light=exp(-to_top*extinction);
    let behind=behind_luminance*(mean_to_light*one_over_pre_exposure);
    let sun_scatter=phase*sun;
    let amb_scatter=river_slw_isotropic_phase()*ambient;
    let transmittance=exp(-(extinction*depth));
    let incoming=amb_scatter+sun_scatter*light_function*shadow*1.0;
    let amount=saturate(scattering*(1.0-transmittance)/extinction_safe);
    let scattered=incoming*amount*(1.0-env_brdf);
    djk_out.luminance=visibility*(scattered+transmittance*(behind*scale_behind));
    djk_out.in_scattering=visibility*scattered;
    djk_out.water_to_scene=transmittance;
    djk_out.water_to_scene_to_light=transmittance*mean_to_light;
    return djk_out;
}

// ShadingModels.ush DefaultLitBxDF for SLW's forward directional light: no
// anisotropy, zero sphere/line extent (point-like sun disc) and UE with
// r.Shading.EnergyConservation 0 (the energy LUTs are not ported yet).
// Returns diffuse in .xyz-of-a and specular in b, before the light colour.
struct RiverSlwDirect {
    float3 diffuse;
    float3 specular;
};

RiverSlwDirect djk_make_RiverSlwDirect(float3 v_diffuse, float3 v_specular) { RiverSlwDirect r = (RiverSlwDirect)0; r.diffuse = v_diffuse; r.specular = v_specular; return r; }

RiverSlwDirect river_slw_direct(float3 n, float3 v, float3 l, float3 diffuse_color, float3 specular_color, float roughness) {
    var djk_out=djk_make_RiverSlwDirect(float3(0.0),float3(0.0));
    let n_dot_l=saturate(dot(n,l));
    if (!(n_dot_l>0.0)) {return djk_out;}
    let h=normalize(v+l);
    let n_dot_h=dot(n,h);let v_dot_h=dot(v,h);
    let n_dot_v=saturate(abs(dot(n,v))+1e-5);
    djk_out.diffuse=diffuse_color*(1.0/3.1415926535897932)*(1.0*n_dot_l);
    let a2=roughness*roughness*roughness*roughness;
    let d0=(n_dot_h*a2-n_dot_h)*n_dot_h+1.0;
    let d=a2/(3.1415926535897932*d0*d0);
    let a=sqrt(a2);
    let vis=0.5/(n_dot_l*(n_dot_v*(1.0-a)+a)+n_dot_v*(n_dot_l*(1.0-a)+a));
    let fc=pow(1.0-v_dot_h,5.0);
    let f=saturate(50.0*specular_color.g)*fc+(1.0-fc)*specular_color;
    djk_out.specular=(1.0*n_dot_l)*((d*vis)*f);
    return djk_out;
}
