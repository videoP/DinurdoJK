// WP04 translated source fragment: crates/jka-client/src/bsp.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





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
    float4 ocean_material;
    float4 ocean_waves;
    float4 ocean_blend_color;
    float4 deform_move_vector;
    float4 deform_move_wave;
};



struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
};


struct IrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};
struct VoxelProbeGiSettings {
    float4 origin_enabled;
    float4 inv_cell;
    float4 bounds_strength;
};

struct ShadowSettings {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
    uint4 dynamic_coverage[4];
};

struct OceanRenderSettings {
    float4 map_scales[3];
    float4 water_color;
    float4 foam_color;
    float4 ocean_info;
    float4 surface;
    float4 clipmap;
    float4 sun_direction_intensity;
    float4 sun_color;
    float4 sky_ambient;
    float4 spray_info;
    float4 spray_bounds[8];
    float4 spray_planes[8];
    float4 swell;
    float4 swell_motion;
    float4 wind_motion;
    float4 authored_bounds;
    float4 authored_plane;
    float4 mask_ranges[8];
    float4 mask_bounds[8];
    uint4 mask_tiles[8];
    float4 mask_triangles[512];
    float4 sky_segments[16];
    float4 appearance_a;
    float4 appearance_b;
    float4 appearance_c;
    float4 hybrid_eye;
    float4 native_frames[10];
    float4 native_clipmap;
    float4 native_detail;
    uint4 mask_fine_tiles[128];
};
struct SkyFogRegion {
    float4 bounds;
    float4 plane;
    float4 segments[16];
};
struct OceanOptics {
    float4x4 inverse_view_projection;
    float4 eye;
    float4 forward;
    float4 fog;
    float4 params;
    float4 minimum[8];
    float4 maximum[8];
    SkyFogRegion sky_regions[8];
    float4 sky_info;
};
[[vk::binding(0, 5)]] Texture2D<float4> ocean_scene : register(t0, space5);
[[vk::binding(1, 5)]] SamplerState ocean_scene_sampler : register(s1, space5);
[[vk::binding(2, 5)]] Texture2D<float4> ocean_scene_depth : register(t2, space5);
[[vk::binding(3, 5)]] ConstantBuffer<OceanOptics> ocean_optics : register(b3, space5);
static const uint CLUSTER_X = 16u;
static const uint CLUSTER_Y = 9u;
static const uint CLUSTER_Z = 24u;
static const float CLUSTER_NEAR = 1.0;
static const float CLUSTER_FAR = 65536.0;
static const float LOCAL_SHADOW_NEAR = 4.0;

static const uint CLASSIC_FULLBRIGHT = 1u;
static const uint CLASSIC_VERTEX_LIGHT = 2u;
static const uint CLASSIC_LIGHTMAP_ONLY = 4u;




#ifndef WP_OVERRIDE_ENABLE_PBR
#define WP_OVERRIDE_ENABLE_PBR (false)
#endif
static const bool ENABLE_PBR = WP_OVERRIDE_ENABLE_PBR;
#ifndef WP_OVERRIDE_ENABLE_POM
#define WP_OVERRIDE_ENABLE_POM (false)
#endif
static const bool ENABLE_POM = WP_OVERRIDE_ENABLE_POM;
#ifndef WP_OVERRIDE_ENABLE_POINT_LIGHTS
#define WP_OVERRIDE_ENABLE_POINT_LIGHTS (false)
#endif
static const bool ENABLE_POINT_LIGHTS = WP_OVERRIDE_ENABLE_POINT_LIGHTS;
#ifndef WP_OVERRIDE_ENABLE_MAP_LIGHT_SIMULATION
#define WP_OVERRIDE_ENABLE_MAP_LIGHT_SIMULATION (false)
#endif
static const bool ENABLE_MAP_LIGHT_SIMULATION = WP_OVERRIDE_ENABLE_MAP_LIGHT_SIMULATION;
#ifndef WP_OVERRIDE_ENABLE_SOURCE_MAP_WORLD
#define WP_OVERRIDE_ENABLE_SOURCE_MAP_WORLD (false)
#endif
static const bool ENABLE_SOURCE_MAP_WORLD = WP_OVERRIDE_ENABLE_SOURCE_MAP_WORLD;
#ifndef WP_OVERRIDE_ENABLE_LEGACY_DLIGHTS
#define WP_OVERRIDE_ENABLE_LEGACY_DLIGHTS (false)
#endif
static const bool ENABLE_LEGACY_DLIGHTS = WP_OVERRIDE_ENABLE_LEGACY_DLIGHTS;
#ifndef WP_OVERRIDE_ENABLE_VERTEX_DLIGHTS
#define WP_OVERRIDE_ENABLE_VERTEX_DLIGHTS (false)
#endif
static const bool ENABLE_VERTEX_DLIGHTS = WP_OVERRIDE_ENABLE_VERTEX_DLIGHTS;
#ifndef WP_OVERRIDE_ENABLE_CLUSTERED_LITE_DLIGHTS
#define WP_OVERRIDE_ENABLE_CLUSTERED_LITE_DLIGHTS (false)
#endif
static const bool ENABLE_CLUSTERED_LITE_DLIGHTS = WP_OVERRIDE_ENABLE_CLUSTERED_LITE_DLIGHTS;
#ifndef WP_OVERRIDE_ENABLE_AREA_LIGHTS
#define WP_OVERRIDE_ENABLE_AREA_LIGHTS (false)
#endif
static const bool ENABLE_AREA_LIGHTS = WP_OVERRIDE_ENABLE_AREA_LIGHTS;
#ifndef WP_OVERRIDE_ENABLE_VOXEL_GI
#define WP_OVERRIDE_ENABLE_VOXEL_GI (false)
#endif
static const bool ENABLE_VOXEL_GI = WP_OVERRIDE_ENABLE_VOXEL_GI;
#ifndef WP_OVERRIDE_ENABLE_IRRADIANCE_VOLUME
#define WP_OVERRIDE_ENABLE_IRRADIANCE_VOLUME (false)
#endif
static const bool ENABLE_IRRADIANCE_VOLUME = WP_OVERRIDE_ENABLE_IRRADIANCE_VOLUME;
#ifndef WP_OVERRIDE_ENABLE_LOCAL_SHADOWS
#define WP_OVERRIDE_ENABLE_LOCAL_SHADOWS (false)
#endif
static const bool ENABLE_LOCAL_SHADOWS = WP_OVERRIDE_ENABLE_LOCAL_SHADOWS;
#ifndef WP_OVERRIDE_ENABLE_CASCADED_SHADOWS
#define WP_OVERRIDE_ENABLE_CASCADED_SHADOWS (false)
#endif
static const bool ENABLE_CASCADED_SHADOWS = WP_OVERRIDE_ENABLE_CASCADED_SHADOWS;
#ifndef WP_OVERRIDE_ENABLE_PLANAR_REFLECTIONS
#define WP_OVERRIDE_ENABLE_PLANAR_REFLECTIONS (false)
#endif
static const bool ENABLE_PLANAR_REFLECTIONS = WP_OVERRIDE_ENABLE_PLANAR_REFLECTIONS;
#ifndef WP_OVERRIDE_ENABLE_OCEAN
#define WP_OVERRIDE_ENABLE_OCEAN (false)
#endif
static const bool ENABLE_OCEAN = WP_OVERRIDE_ENABLE_OCEAN;

#ifndef WP_OVERRIDE_ENABLE_LEGACY_FOG
#define WP_OVERRIDE_ENABLE_LEGACY_FOG (false)
#endif
static const bool ENABLE_LEGACY_FOG = WP_OVERRIDE_ENABLE_LEGACY_FOG;

#ifndef WP_OVERRIDE_ENABLE_JUMP_SHADE
#define WP_OVERRIDE_ENABLE_JUMP_SHADE (false)
#endif
static const bool ENABLE_JUMP_SHADE = WP_OVERRIDE_ENABLE_JUMP_SHADE;




#ifndef WP_OVERRIDE_ENABLE_CLASSIC_RENDER_FLAGS
#define WP_OVERRIDE_ENABLE_CLASSIC_RENDER_FLAGS (true)
#endif
static const bool ENABLE_CLASSIC_RENDER_FLAGS = WP_OVERRIDE_ENABLE_CLASSIC_RENDER_FLAGS; 
#ifndef WP_OVERRIDE_ENABLE_BAKED_SUN_RELIGHT
#define WP_OVERRIDE_ENABLE_BAKED_SUN_RELIGHT (false)
#endif
static const bool ENABLE_BAKED_SUN_RELIGHT = WP_OVERRIDE_ENABLE_BAKED_SUN_RELIGHT;
#ifndef WP_OVERRIDE_ENABLE_STATIC_BSP_AO
#define WP_OVERRIDE_ENABLE_STATIC_BSP_AO (true)
#endif
static const bool ENABLE_STATIC_BSP_AO = WP_OVERRIDE_ENABLE_STATIC_BSP_AO; 
#ifndef WP_OVERRIDE_ENABLE_DELUXE
#define WP_OVERRIDE_ENABLE_DELUXE (true)
#endif
static const bool ENABLE_DELUXE = WP_OVERRIDE_ENABLE_DELUXE; 
#ifndef WP_OVERRIDE_ENABLE_DELUXE_SPECULAR
#define WP_OVERRIDE_ENABLE_DELUXE_SPECULAR (true)
#endif
static const bool ENABLE_DELUXE_SPECULAR = WP_OVERRIDE_ENABLE_DELUXE_SPECULAR; 
#ifndef WP_OVERRIDE_ENABLE_PLANAR_DEBUG
#define WP_OVERRIDE_ENABLE_PLANAR_DEBUG (true)
#endif
static const bool ENABLE_PLANAR_DEBUG = WP_OVERRIDE_ENABLE_PLANAR_DEBUG; 
#ifndef WP_OVERRIDE_ENABLE_DETAIL_TEXTURES
#define WP_OVERRIDE_ENABLE_DETAIL_TEXTURES (false)
#endif
static const bool ENABLE_DETAIL_TEXTURES = WP_OVERRIDE_ENABLE_DETAIL_TEXTURES;
#ifndef WP_OVERRIDE_ENABLE_DYNAMIC_LIGHT_DEBUG
#define WP_OVERRIDE_ENABLE_DYNAMIC_LIGHT_DEBUG (true)
#endif
static const bool ENABLE_DYNAMIC_LIGHT_DEBUG = WP_OVERRIDE_ENABLE_DYNAMIC_LIGHT_DEBUG; 


#ifndef WP_OVERRIDE_ENABLE_SKY_DEBUG
#define WP_OVERRIDE_ENABLE_SKY_DEBUG (true)
#endif
static const bool ENABLE_SKY_DEBUG = WP_OVERRIDE_ENABLE_SKY_DEBUG;


#ifndef WP_OVERRIDE_ENABLE_SURFACE_DEFORMATION
#define WP_OVERRIDE_ENABLE_SURFACE_DEFORMATION (true)
#endif
static const bool ENABLE_SURFACE_DEFORMATION = WP_OVERRIDE_ENABLE_SURFACE_DEFORMATION;


#ifndef WP_OVERRIDE_ENABLE_ALPHA_TEST
#define WP_OVERRIDE_ENABLE_ALPHA_TEST (true)
#endif
static const bool ENABLE_ALPHA_TEST = WP_OVERRIDE_ENABLE_ALPHA_TEST;





#ifndef WP_OVERRIDE_MATERIAL_KEY_FLAGS
#define WP_OVERRIDE_MATERIAL_KEY_FLAGS (0u)
#endif
static const uint MATERIAL_KEY_FLAGS = WP_OVERRIDE_MATERIAL_KEY_FLAGS;
#ifndef WP_OVERRIDE_MATERIAL_KEY_FLAGS_MASK
#define WP_OVERRIDE_MATERIAL_KEY_FLAGS_MASK (0u)
#endif
static const uint MATERIAL_KEY_FLAGS_MASK = WP_OVERRIDE_MATERIAL_KEY_FLAGS_MASK;
#ifndef WP_OVERRIDE_MATERIAL_KEY_FLAGS_W
#define WP_OVERRIDE_MATERIAL_KEY_FLAGS_W (0u)
#endif
static const uint MATERIAL_KEY_FLAGS_W = WP_OVERRIDE_MATERIAL_KEY_FLAGS_W;
#ifndef WP_OVERRIDE_MATERIAL_KEY_FLAGS_W_MASK
#define WP_OVERRIDE_MATERIAL_KEY_FLAGS_W_MASK (0u)
#endif
static const uint MATERIAL_KEY_FLAGS_W_MASK = WP_OVERRIDE_MATERIAL_KEY_FLAGS_W_MASK;

#ifndef WP_OVERRIDE_MATERIAL_KEY_TC_GEN
#define WP_OVERRIDE_MATERIAL_KEY_TC_GEN (4294967295u)
#endif
static const uint MATERIAL_KEY_TC_GEN = WP_OVERRIDE_MATERIAL_KEY_TC_GEN;

#ifndef WP_OVERRIDE_MATERIAL_KEY_ALPHA_FUNC
#define WP_OVERRIDE_MATERIAL_KEY_ALPHA_FUNC (0u)
#endif
static const uint MATERIAL_KEY_ALPHA_FUNC = WP_OVERRIDE_MATERIAL_KEY_ALPHA_FUNC;





#ifndef WP_OVERRIDE_PBR_SHARED_MATERIAL_EVAL
#define WP_OVERRIDE_PBR_SHARED_MATERIAL_EVAL (true)
#endif
static const bool PBR_SHARED_MATERIAL_EVAL = WP_OVERRIDE_PBR_SHARED_MATERIAL_EVAL;
#ifndef WP_OVERRIDE_PBR_SHARED_TANGENT_FRAME
#define WP_OVERRIDE_PBR_SHARED_TANGENT_FRAME (true)
#endif
static const bool PBR_SHARED_TANGENT_FRAME = WP_OVERRIDE_PBR_SHARED_TANGENT_FRAME;
#ifndef WP_OVERRIDE_POM_MIP_AWARE
#define WP_OVERRIDE_POM_MIP_AWARE (true)
#endif
static const bool POM_MIP_AWARE = WP_OVERRIDE_POM_MIP_AWARE;
#ifndef WP_OVERRIDE_POM_ADAPTIVE_STEPS
#define WP_OVERRIDE_POM_ADAPTIVE_STEPS (false)
#endif
static const bool POM_ADAPTIVE_STEPS = WP_OVERRIDE_POM_ADAPTIVE_STEPS;
#ifndef WP_OVERRIDE_PBR_COMPANION_SAMPLER
#define WP_OVERRIDE_PBR_COMPANION_SAMPLER (false)
#endif
static const bool PBR_COMPANION_SAMPLER = WP_OVERRIDE_PBR_COMPANION_SAMPLER;
#ifndef WP_OVERRIDE_PBR_VERTEX_LIGHTGRID
#define WP_OVERRIDE_PBR_VERTEX_LIGHTGRID (false)
#endif
static const bool PBR_VERTEX_LIGHTGRID = WP_OVERRIDE_PBR_VERTEX_LIGHTGRID;
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);
[[vk::binding(34, 1)]] Texture2DArray<float4> baked_local_texture : register(t34, space1);

[[vk::binding(35, 1)]] Texture2D<float4> static_sun_aux : register(t35, space1);
[[vk::binding(2, 1)]] Texture2D<float4> lightmap_texture : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState lightmap_sampler : register(s3, space1);
[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);
[[vk::binding(5, 1)]] Texture2D<float4> sky_rt : register(t5, space1);
[[vk::binding(6, 1)]] Texture2D<float4> sky_bk : register(t6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> sky_lf : register(t7, space1);
[[vk::binding(8, 1)]] Texture2D<float4> sky_ft : register(t8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> sky_up : register(t9, space1);
[[vk::binding(10, 1)]] Texture2D<float4> sky_dn : register(t10, space1);
[[vk::binding(11, 1)]] SamplerState sky_sampler : register(s11, space1);


[[vk::binding(32, 1)]] ConstantBuffer<Material> additive_stage1 : register(b32, space1);
[[vk::binding(33, 1)]] ConstantBuffer<Material> additive_stage2 : register(b33, space1);
[[vk::binding(24, 1)]] SamplerState additive_clamp_sampler : register(s24, space1);


[[vk::binding(12, 1)]] Texture2D<float4> normal_texture : register(t12, space1);
[[vk::binding(13, 1)]] Texture2D<float4> roughness_texture : register(t13, space1);
[[vk::binding(14, 1)]] Texture2D<float4> height_texture : register(t14, space1);
[[vk::binding(15, 1)]] ConstantBuffer<SurfaceFogSettings> surface_fog : register(b15, space1);
[[vk::binding(16, 1)]] Texture2D<float4> metallic_texture : register(t16, space1);
[[vk::binding(17, 1)]] Texture2D<float4> specular_texture : register(t17, space1);
[[vk::binding(18, 1)]] Texture2D<float4> emissive_texture : register(t18, space1);
[[vk::binding(19, 1)]] TextureCube<float4> reflection_probe_texture : register(t19, space1);
[[vk::binding(20, 1)]] SamplerState reflection_probe_sampler : register(s20, space1);
[[vk::binding(36, 1)]] Texture2D<float4> environment_brdf : register(t36, space1);
[[vk::binding(28, 1)]] SamplerState pbr_sampler : register(s28, space1);
[[vk::binding(29, 1)]] Texture2D<float4> deluxemap_texture : register(t29, space1);
[[vk::binding(30, 1)]] Texture2D<float4> detail_texture : register(t30, space1);
[[vk::binding(31, 1)]] SamplerState detail_sampler : register(s31, space1);
[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);
[[vk::binding(1, 2)]] StructuredBuffer<ClusterRecord> light_clusters : register(t1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);
[[vk::binding(3, 2)]] ConstantBuffer<PbrSettings> pbr_settings : register(b3, space2);
[[vk::binding(4, 2)]] TextureCubeArray<float> local_shadow_texture : register(t4, space2);
[[vk::binding(5, 2)]] SamplerComparisonState local_shadow_sampler : register(s5, space2);
[[vk::binding(6, 2)]] Texture3D<float4> static_lightgrid_direction : register(t6, space2);
[[vk::binding(7, 2)]] Texture3D<float4> static_lightgrid_lighting : register(t7, space2);
[[vk::binding(8, 2)]] SamplerState static_lightgrid_sampler : register(s8, space2);
[[vk::binding(9, 2)]] ConstantBuffer<StaticLightGridSettings> static_lightgrid : register(b9, space2);
[[vk::binding(10, 2)]] Texture3D<float4> voxel_gi_point : register(t10, space2);
[[vk::binding(11, 2)]] Texture3D<float4> voxel_gi_area : register(t11, space2);
[[vk::binding(12, 2)]] ConstantBuffer<VoxelProbeGiSettings> voxel_gi : register(b12, space2);
[[vk::binding(13, 2)]] Texture3D<float4> irradiance_volume : register(t13, space2);
[[vk::binding(14, 2)]] ConstantBuffer<IrradianceVolumeSettings> irradiance_volume_info : register(b14, space2);
[[vk::binding(16, 2)]] StructuredBuffer<uint> legacy_dlight_surface_masks : register(t16, space2);
[[vk::binding(0, 3)]] Texture2DArray<float> shadow_texture : register(t0, space3);
[[vk::binding(1, 3)]] SamplerComparisonState shadow_sampler : register(s1, space3);
[[vk::binding(2, 3)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space3);
[[vk::binding(3, 3)]] ConstantBuffer<LegacyFogControl> legacy_fog : register(b3, space3);
[[vk::binding(4, 3)]] Texture2D<float4> weather_occlusion_height : register(t4, space3);
[[vk::binding(5, 3)]] ConstantBuffer<WeatherSurfaceSettings> weather_surface : register(b5, space3);
[[vk::binding(6, 3)]] SamplerState weather_occlusion_sampler : register(s6, space3);
[[vk::binding(7, 3)]] Texture2DArray<float> sky_admission_texture : register(t7, space3);
[[vk::binding(0, 4)]] Texture2DArray<float4> planar_reflection_texture : register(t0, space4);
[[vk::binding(1, 4)]] SamplerState planar_reflection_sampler : register(s1, space4);
[[vk::binding(2, 4)]] ConstantBuffer<PlanarReflectionSettings> planar_reflection : register(b2, space4);
[[vk::binding(0, 6)]] Texture2DArray<float4> ocean_displacement : register(t0, space6);

[[vk::binding(12, 6)]] Texture2DArray<float4> ocean_displacement_medium : register(t12, space6);
[[vk::binding(13, 6)]] Texture2DArray<float4> ocean_displacement_far : register(t13, space6);
[[vk::binding(1, 6)]] Texture2DArray<float4> ocean_normal : register(t1, space6);
[[vk::binding(2, 6)]] SamplerState ocean_sampler : register(s2, space6);
[[vk::binding(3, 6)]] ConstantBuffer<OceanRenderSettings> ocean : register(b3, space6);
[[vk::binding(5, 6)]] StructuredBuffer<float> ocean_windrow : register(t5, space6);
[[vk::binding(14, 6)]] StructuredBuffer<float> ocean_windrow_medium : register(t14, space6);
[[vk::binding(15, 6)]] StructuredBuffer<float> ocean_windrow_far : register(t15, space6);
struct OceanInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};
struct OceanInteractionDomains {
    OceanInteractionDomain domains[4];
};
[[vk::binding(6, 6)]] Texture2DArray<float4> ocean_interaction_field : register(t6, space6);
[[vk::binding(7, 6)]] ConstantBuffer<OceanInteractionDomains> ocean_interaction : register(b7, space6);
struct CoastalParams {
    float4 grid;
    uint4 control;
    float4 limits;
};
struct CoastalPresentation {
    float4 previous;
    float4 current;
    float4 slopes;
    float4 accounting;
};
struct CoastalSurface {
    uint failed;
    uint pad0;
    uint pad1;
    uint pad2;
    CoastalPresentation cells[];
};
struct CoastalSample {
    float4 field;
    float2 slope;
};
[[vk::binding(9, 6)]] ConstantBuffer<CoastalParams> coastal_params : register(b9, space6);
[[vk::binding(10, 6)]] StructuredBuffer<int4> coastal_lookup : register(t10, space6);
[[vk::binding(11, 6)]] StructuredBuffer<CoastalSurface> coastal_surface : register(t11, space6);
uint coastal_hash(int2 coordinate) {
    return (uint(coordinate.x)*73856093u)^(uint(coordinate.y)*19349663u);
}
uint coastal_cell(int2 coordinate) {
    let tile=int2(floor(float2(coordinate)/16.0));
    let local=coordinate-tile*16;
    var index=coastal_hash(tile)&coastal_params.control.y;
    for (var probe=0u;probe<=coastal_params.control.y;probe++) {
        let record=coastal_lookup[index];
        if (record.w==0) {return 0xffffffffu;}
        if (all(record.xy==tile)) {
            let address=uint(record.z+local.y*16+local.x);
            if (coastal_params.control.w!=0u) {return asuint(coastal_lookup[address/4u][address%4u]);}
            return address;
        }
        index=(index+1u)&coastal_params.control.y;
    }
    return 0xffffffffu;
}
bool coastal_open_at(int2 coordinate, uint axis) {
    let k=coastal_cell(coordinate);if (k==0xffffffffu) {return false;}
    return (uint(coastal_surface[0].cells[k].accounting.w)&(1u<<axis))!=0u;
}
bool coastal_connected(int2 a, int2 b) {
    let delta=b-a;if (all(delta==int2(0))) {return true;}
    let x=select(delta.x>0, 1u, 0u);let y=select(delta.y>0, 3u, 2u);
    if (delta.x==0) {return coastal_open_at(a,y);}
    if (delta.y==0) {return coastal_open_at(a,x);}
    return (coastal_open_at(a,x)&&coastal_open_at(int2(b.x,a.y),y))
        ||(coastal_open_at(a,y)&&coastal_open_at(int2(a.x,b.y),x));
}






bool ocean_sky_exterior(float2 position) {
    return ocean.authored_plane.w > 1.5
        && (any(position < ocean.authored_bounds.xy)
            || any(position > ocean.authored_bounds.zw));
}

CoastalSample sample_coastal(float3 position) {
    var result: CoastalSample = (CoastalSample)0;
    result.field=float4(0.0);result.slope=float2(0.0);
    
    if (ocean_sky_exterior(position.xz) || coastal_params.control.x==0u
        || coastal_surface[0].failed!=0u || ocean.authored_plane.w<0.5
        || abs(ocean.spray_planes[0].z-coastal_params.grid.w)>0.1
        || abs(position.y-coastal_params.grid.z)>0.5) {return result;}
    let cell=position.xz*float2(1.0,-1.0)/coastal_params.grid.x-float2(0.5);
    let base=int2(floor(cell));let blend=frac(cell);
    let anchor=int2(floor(cell+float2(0.5)));
    let alpha=coastal_params.limits.x;
    var total=0.0;var retained=0.0;
    for (var corner=0u;corner<4u;corner++) {
        let offset=int2(int(corner&1u),int(corner>>1u));
        if (!coastal_connected(anchor,base+offset)) {continue;}
        let k=coastal_cell(base+offset);if (k==0xffffffffu) {continue;}
        let record=coastal_surface[0].cells[k];
        let wp_sample_value=lerp(record.previous, record.current, alpha);
        let geometric_weight=select(offset.x==1, blend.x, 1.0-blend.x)*select(offset.y==1, blend.y, 1.0-blend.y);
        retained+=geometric_weight;
        let w=geometric_weight*wp_sample_value.w;
        result.field=float4(result.field.xyz+wp_sample_value.xyz*w,result.field.w);
        result.slope+=lerp(record.slopes.xy, record.slopes.zw, alpha)*w;
        total+=w;
    }
    if (total>0.00001) {result.field=float4(result.field.xyz/total,result.field.w);result.slope/=total;}
    result.field.w=total/max(retained,0.00001);
    return result;
}



float4 sample_ocean_interaction(float3 position) {
    if (ocean_interaction.domains[0].controls.w < 0.5) { return float4(0.0); }
    let body_bounds = select(ocean.authored_plane.w > 0.5, ocean.spray_bounds[0], ocean.authored_bounds);
    let body_id = select(ocean.authored_plane.w > 0.5, ocean.spray_planes[0].z+1.0, 0.0);
    for (var i = 0u; i < 4u; i++) {
        let domain = ocean_interaction.domains[i];
        if (domain.controls.x < 0.5 || abs(domain.identity.x-body_id) > 0.1 || abs(domain.region.w-position.y) > 0.5
            || any(abs(domain.bounds-body_bounds) > float4(0.1))) { continue; }
        let uv = (position.xz-domain.region.xy)*domain.region.z;
        if (any(uv < float2(0.0)) || any(uv > float2(1.0))) { return float4(0.0); }
        let field = wp_sample_level(ocean_interaction_field, ocean_sampler, uv, int(i), 0.0);
        return float4(field.xyz*domain.controls.z, domain.controls.y);
    }
    return float4(0.0);
}






struct VertexOut {
    precise float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] float ocean_wave_height : TEXCOORD8;
    [[vk::location(9)]] float2 ocean_uv_m : TEXCOORD9;
    [[vk::location(10)]] nointerpolation float ocean_vertex : TEXCOORD10;
    [[vk::location(11)]] float4 pbr_lightgrid_direction : TEXCOORD11;
    [[vk::location(12)]] float4 pbr_lightgrid_lighting : TEXCOORD12;
    [[vk::location(13)]] float3 vertex_dlight : TEXCOORD13;
    [[vk::location(14)]] nointerpolation uint legacy_dlight_bits : TEXCOORD14;
    [[vk::location(15)]] nointerpolation float4 baked_sun_fit : TEXCOORD15;
};





struct AdditiveVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 additive_uv1 : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] centroid float2 additive_uv2 : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] centroid float2 lightmap_uv : TEXCOORD8;
};































bool is_ocean_vertex(VertexIn wp_input) {
    return wp_input.static_ao < -0.5;
}








float2 ocean_clipmap_center(VertexIn wp_input) {
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = select(use_uniform_bounds, ocean.authored_bounds.xy, wp_input.uv);
    let maximum = select(use_uniform_bounds, ocean.authored_bounds.zw, wp_input.lightmap_uv);
    let static_step = select(wp_input.color.b > 0.0, wp_input.color.b, max(ocean.clipmap.z,1.0));
    let step = select(promoted_dynamic, max(ocean.wind_motion.w,1.0), static_step);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let origin = select(sky_enabled, ocean.clipmap.xy, clamp(ocean.clipmap.xy,minimum,maximum));
    return round(origin / step) * step;
}

float3 ocean_clipmap_position(VertexIn wp_input) {
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = select(use_uniform_bounds, ocean.authored_bounds.xy, wp_input.uv);
    let maximum = select(use_uniform_bounds, ocean.authored_bounds.zw, wp_input.lightmap_uv);
    let static_step = select(wp_input.color.b > 0.0, wp_input.color.b, max(ocean.clipmap.z,1.0));
    let step = select(promoted_dynamic, max(ocean.wind_motion.w,1.0), static_step);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let centre = ocean_clipmap_center(wp_input);

    var offset = wp_input.position.xz;
    if (promoted_dynamic) {
        
        
        
        
        let spacing = max(wp_input.color.r, 1.0e-4);
        let vertex_half = max(abs(wp_input.color.g), 1.0);
        let requested_half = max(ocean.authored_plane.y, 1.0);
        let active_half = select(wp_input.color.g < 0.0, min(max(32.0, requested_half * 0.5), vertex_half), min(requested_half, vertex_half));
        let cell = round(wp_input.position.xz / spacing);
        let on_outer_edge = max(abs(cell.x), abs(cell.y)) >= active_half - 0.25;
        if (on_outer_edge && spacing < step - 0.25) {
            let parent = spacing * 2.0;
            offset = round(offset / parent) * parent;
        }
    } else {
        let snap = wp_input.color.g;
        if (snap > 0.0) {
            offset = round(offset / snap) * snap;
        }
    }
    let unfolded = centre + offset;
    let folded = select(sky_enabled, unfolded, clamp(unfolded, minimum, maximum));
    
    
    let vertex_height = select(promoted_dynamic, ocean.spray_planes[0].x, wp_input.position.y);
    return float3(folded.x, select(ocean.authored_plane.x > 0.0, ocean.authored_plane.y, vertex_height), folded.y);
}




bool ocean_mask_contains(int slot, float2 p) {
    if (slot < 0 || slot >= 8) {
        return true;
    }
    let range = ocean.mask_ranges[slot];
    let count = uint(range.y);
    let bounds = ocean.mask_bounds[slot];
    if (range.z > 0.5) {
        
        
        if (any(p < bounds.xy) || any(p > bounds.zw)) {
            for (var i = 0u; i < uint(range.z); i = i + 1u) {
                let segment = ocean.sky_segments[i];
                let side = uint(segment.w);
                if ((side == 1u && p.x <= segment.x + 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 2u && p.x >= segment.x - 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 3u && p.y <= segment.x + 2.0 && p.x >= segment.y && p.x <= segment.z)
                    || (side == 4u && p.y >= segment.x - 2.0 && p.x >= segment.y && p.x <= segment.z)) {
                    return true;
                }
            }
            
            
            let xside = select(p.x < bounds.x, 1u, select(p.x > bounds.z, 2u, 0u));
            let zside = select(p.y < bounds.y, 3u, select(p.y > bounds.w, 4u, 0u));
            if (xside != 0u && zside != 0u) {
                let xc = select(xside == 1u, bounds.x, bounds.z);
                let zc = select(zside == 3u, bounds.y, bounds.w);
                var found_x = false;
                var found_z = false;
                for (var i = 0u; i < uint(range.z); i = i + 1u) {
                    let s = ocean.sky_segments[i];
                    let side = uint(s.w);
                    if (side == xside && zc >= s.y - 2.0 && zc <= s.z + 2.0) { found_x = true; }
                    if (side == zside && xc >= s.y - 2.0 && xc <= s.z + 2.0) { found_z = true; }
                }
                if (found_x && found_z) { return true; }
            }
            return false;
        }
    }
    if (count == 0u) { return true; }
    if (any(p < bounds.xy) || any(p > bounds.zw)) { return false; }
    let tile_xy = uint2(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (ocean.mask_tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let first = uint(range.x);
    let tolerance = 0.75;
    for (var i = 0u; i < count; i = i + 1u) {
        let t0 = ocean.mask_triangles[(first + i) * 2u];
        let t1 = ocean.mask_triangles[(first + i) * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;

        
        
        
        
        let lo = min(a, min(b, c)) - float2(tolerance);
        let hi = max(a, max(b, c)) + float2(tolerance);
        if (any(p < lo) || any(p > hi)) {
            continue;
        }

        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        if ((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance)) {
            return true;
        }
    }
    return false;
}







float promoted_ocean_edge_weight(float3 position, float2 mesh_center) {
    if (floor(ocean.appearance_a.w) < 0.5 || ocean.authored_plane.w < 0.5) { return 1.0; }
    
    
    let radius = ocean.appearance_c.w;
    if (radius <= 0.0) { return 1.0; }
    
    
    
    let seam_cell = min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    let seam_fade = max(seam_cell * 2.0, 1.0);
    let outer_distance = radius - max(abs(position.x-mesh_center.x),
        abs(position.z-mesh_center.y));
    return smoothstep(0.0, seam_fade, outer_distance);
}

float4 sample_ocean_displacement(float3 position, bool is_ocean, float2 mesh_center) {
    if (!is_ocean) {
        return float4(0.0);
    }
    let edge_weight = promoted_ocean_edge_weight(position, mesh_center);
    if (edge_weight <= 0.0) { return float4(0.0); }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let camera_distance_m = distance(position, camera.camera_pos_time.xyz) / units_per_meter;
    
    
    let distance_factor = min(exp(-(camera_distance_m - 150.0) * 0.007), 1.0);
    let world_m = position.xz / units_per_meter;
    var displacement_m = float3(0.0);
    var crest_scale = 1.0;
    
    
    
    
    
    var medium_weight = 0.0;
    var far_weight = 0.0;
    if (ocean.appearance_c.y > 0.5) {
        let half_cells = select(ocean.authored_plane.w > 0.5, max(ocean.authored_plane.y,1.0), 128.0);
        let base_spacing = ocean.appearance_c.z;
        let square_radius = max(abs(position.x-mesh_center.x),abs(position.z-mesh_center.y));
        let near_seam = half_cells * base_spacing * 2.0;
        let middle_seam = half_cells * base_spacing * 4.0;
        
        medium_weight = smoothstep(near_seam,near_seam+base_spacing*16.0,square_radius);
        far_weight = smoothstep(middle_seam,middle_seam+base_spacing*32.0,square_radius);
    }
    if (ocean.map_scales[0].z > 0.0) {
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let uv=world_m * float2(1.0,-1.0) * scale.xy;
        var wp_sample_value: float4 = (float4)0;
        
        
        
        if (far_weight >= 1.0) {
            wp_sample_value=wp_sample_level(ocean_displacement_far, ocean_sampler, uv, int(i), 0.0);
        } else if (medium_weight >= 1.0 && far_weight <= 0.0) {
            wp_sample_value=wp_sample_level(ocean_displacement_medium, ocean_sampler, uv, int(i), 0.0);
        } else if (medium_weight <= 0.0) {
            wp_sample_value=wp_sample_level(ocean_displacement, ocean_sampler, uv, int(i), 0.0);
        } else {
            let medium=wp_sample_level(ocean_displacement_medium, ocean_sampler, uv, int(i), 0.0);
            if (far_weight > 0.0) {
                let far=wp_sample_level(ocean_displacement_far, ocean_sampler, uv, int(i), 0.0);
                wp_sample_value=lerp(medium, far, far_weight);
            } else {
                let live=wp_sample_level(ocean_displacement, ocean_sampler, uv, int(i), 0.0);
                wp_sample_value=lerp(live, medium, medium_weight);
            }
        }
        displacement_m += wp_sample_value.xyz * float3(1.0,1.0,-1.0) * scale.z;
        if (wp_sample_value.w < 0.0) { crest_scale = -wp_sample_value.w; }
    }
    }
    displacement_m.x *= ocean.swell_motion.z;
    displacement_m.z *= ocean.swell_motion.z;
    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    let horizontal = ocean.swell.w * ocean.swell_motion.y * cos(phase) * crest_scale;
    displacement_m += float3(ocean.swell.x * horizontal, ocean.swell.w * sin(phase), ocean.swell.y * horizontal);
    let coastal=sample_coastal(position);
    
    
    displacement_m=lerp(displacement_m, float3(0.0,coastal.field.x/units_per_meter,0.0), coastal.field.w);
    
    
    let interaction = sample_ocean_interaction(position);
    displacement_m.y += interaction.x / units_per_meter;
    
    
    if (ocean.hybrid_eye.y > 0.5) {
        let eye_distance_m = distance(position.xz, camera.camera_pos_time.xz) / units_per_meter;
        displacement_m.y += ocean.hybrid_eye.x * (1.0 - smoothstep(0.0, 60.0, eye_distance_m));
    }
    
    
    return float4(displacement_m * distance_factor * edge_weight,
        displacement_m.y * edge_weight);
}



float local_light_attenuation(PointLight light, float distance_to_light) {
    
    
    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {
        
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    if (light.shadow.w >= 0.5 && !ENABLE_CLUSTERED_LITE_DLIGHTS) {
        
        
        
        let x = distance_to_light / radius;
        if (lighting_settings.map_minlight.w > 0.5) {
            
            
            
            let x2 = x * x;
            let window = clamp(1.0 - x2 * x2, 0.0, 1.0);
            return window * window * (0.25 / (0.25 + x2)) * 2.04;
        }
        return max(1.0 - x * x, 0.0);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}













VertexOut world_vertex(VertexIn wp_input, uint instance_index, uint legacy_dlight_surface_id) {
    var wp_output: VertexOut = (VertexOut)0;
    
    
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    let ocean_vertex = is_ocean_vertex(wp_input);
    var source_position = wp_input.position;
    var source_normal = wp_input.normal;
    var ocean_grid_center = float2(0.0);
    if (ocean_vertex) {
        ocean_grid_center = ocean_clipmap_center(wp_input);
        source_position = ocean_clipmap_position(wp_input);
        source_normal = float3(0.0, 1.0, 0.0);
    }
    var deformation = float4(source_position, 0.0);
    if (ENABLE_SURFACE_DEFORMATION) {
        deformation = deform_surface_deformation_vertex(
            source_position,
            source_normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    let ocean_sample = sample_ocean_displacement(deformation.xyz, ocean_vertex, ocean_grid_center);
    let ocean_displacement_m = ocean_sample.xyz;
    let world_position = foliage_wind_position(
        deformation.xyz + ocean_displacement_m * max(ocean.ocean_info.z, 0.001),
        material_flags_w(), camera.foliage_wind);
    wp_output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    if (ocean_vertex && wp_output.clip_position.w > 0.0) {
        
        
        
        
        
        wp_output.clip_position.z = max(wp_output.clip_position.z, wp_output.clip_position.w * 0.000001);
    }
    wp_output.uv = float2(0.0);
    if (!ocean_vertex) {
        wp_output.uv = generated_uv(wp_input);
    }
    wp_output.lightmap_uv = wp_input.lightmap_uv;
    wp_output.color = wp_input.color;
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) {
        wp_output.color = baked_additive_vertex_gain(wp_input.color, wp_input.lightmap_uv.x);
    }
    wp_output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, wp_input.static_ao);
    wp_output.world_position = world_position;
    wp_output.world_normal = normalize(source_normal);
    if (ENABLE_SURFACE_DEFORMATION) {
        wp_output.world_normal = surface_deformation_vertex_normal(
            source_position, source_normal, material_flags_w(), instance_index, allow_shell
        );
    }
    wp_output.baked_sun_fit = float4(0.0);
    if (ENABLE_BAKED_SUN_RELIGHT && instance_index == 0u) {
        let surface_count = wp_length(legacy_dlight_surface_masks) / 5u;
        if (legacy_dlight_surface_id < surface_count) {
            let base = surface_count + legacy_dlight_surface_id * 4u;
            wp_output.baked_sun_fit = asfloat(uint4(
                legacy_dlight_surface_masks[base], legacy_dlight_surface_masks[base + 1u],
                legacy_dlight_surface_masks[base + 2u], legacy_dlight_surface_masks[base + 3u]));
        }
    }
    wp_output.vertex_dlight = transient_vertex_dlight(world_position, wp_output.world_normal);
    wp_output.shell_kind = select(instance_index != 0u, 1u, 0u);
    wp_output.shell_coverage = deformation.w;
    wp_output.ocean_wave_height = ocean_sample.w;
    wp_output.ocean_uv_m = deformation.xz / max(ocean.ocean_info.z, 0.001);
    
    
    let ocean_mask_slot = select(ocean.authored_plane.w > 0.5, ocean.spray_planes[0].z, wp_input.color.a);
    wp_output.ocean_vertex = select(ocean_vertex, 2.0 + ocean_mask_slot, 0.0);
    let vertex_lightgrid = sample_vertex_static_lightgrid(world_position, wp_output.world_normal);
    wp_output.pbr_lightgrid_direction = vertex_lightgrid.direction;
    wp_output.pbr_lightgrid_lighting = vertex_lightgrid.lighting;
    
    
    
    
    
    var legacy_dlight_bits = 0u;
    if (ENABLE_LEGACY_DLIGHTS) {
        legacy_dlight_bits = 0xffffffffu;
        if (instance_index == 0u && legacy_dlight_surface_id != 0xffffffffu) {
            if (legacy_dlight_surface_id < wp_length(legacy_dlight_surface_masks)) {
                legacy_dlight_bits = legacy_dlight_surface_masks[legacy_dlight_surface_id];
            } else {
                legacy_dlight_bits = 0u;
            }
        }
    }
    wp_output.legacy_dlight_bits = legacy_dlight_bits;
    return wp_output;
}









[shader("vertex")]
VertexOut vs_autosprite(VertexIn wp_input, uint instance_index : SV_InstanceID) {
    return world_vertex(autosprite_input(wp_input), instance_index, 0xffffffffu);
}

[shader("vertex")]
VertexOut vs_autosprite_legacy(VertexIn wp_input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return world_vertex(autosprite_input(wp_input), instance_index, legacy_dlight_surface_id);
}

[shader("vertex")]
VertexOut vs_autosprite2(VertexIn wp_input, uint instance_index : SV_InstanceID) {
    return world_vertex(autosprite2_input(wp_input), instance_index, 0xffffffffu);
}

[shader("vertex")]
VertexOut vs_autosprite2_legacy(VertexIn wp_input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return world_vertex(autosprite2_input(wp_input), instance_index, legacy_dlight_surface_id);
}




[shader("vertex")]
VertexOut vs_move(VertexIn wp_input, uint instance_index : SV_InstanceID) {
    return world_vertex(moved_shader_input(wp_input), instance_index, 0xffffffffu);
}
[shader("vertex")]
VertexOut vs_move_legacy(VertexIn wp_input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return world_vertex(moved_shader_input(wp_input), instance_index, legacy_dlight_surface_id);
}

[shader("vertex")]
VertexOut vs_main(VertexIn wp_input, uint instance_index : SV_InstanceID) {
    return world_vertex(wp_input, instance_index, 0xffffffffu);
}

[shader("vertex")]
VertexOut vs_main_legacy(VertexIn wp_input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return world_vertex(wp_input, instance_index, legacy_dlight_surface_id);
}




struct NativeOceanVertexIn {
    [[vk::location(0)]] float2 position : TEXCOORD0;
    [[vk::location(1)]] float2 level : TEXCOORD1;
};

float2 native_ocean_mod2(float2 x) {
    return x - 2.0 * floor(x * 0.5);
}




float2 native_ocean_grid(NativeOceanVertexIn wp_input) {
    let levels = int(ocean.native_clipmap.y);
    let segments = ocean.native_clipmap.x;
    let level = int(clamp(wp_input.level.x, 0.0, float(levels - 1)));
    let frame = ocean.native_frames[level];
    let finer = ocean.native_frames[max(level - 1, 0)];
    let cell = frame.z;
    let lattice = wp_input.position * frame.w;
    let inner = max(abs(lattice.x), abs(lattice.y)) <= segments / 4.0 && level > 0;
    let index = lattice + select(inner, (finer.xy - frame.xy) * frame.w, float2(0.0));
    let snapped = frame.xy + index * cell;
    let reach = max(abs(snapped.x - ocean.native_clipmap.z), abs(snapped.y - ocean.native_clipmap.w))
        / (cell * (segments / 2.0));
    let receding = select(level == int(ocean.native_detail.x), ocean.native_detail.y, 0.0);
    let morph = max(smoothstep(0.6, 0.85, reach), receding);
    return snapped - native_ocean_mod2(index) * morph * cell;
}

[shader("vertex")]
VertexOut vs_ocean_native(NativeOceanVertexIn wp_input) {
    var wp_output: VertexOut = (VertexOut)0;
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let unfolded = native_ocean_grid(wp_input) * units_per_meter;
    
    
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let folded = select(promoted_dynamic && !sky_enabled, clamp(unfolded, ocean.authored_bounds.xy, ocean.authored_bounds.zw), unfolded);
    let source_position = float3(folded.x, ocean.native_detail.z, folded.y);
    let ocean_sample = sample_ocean_displacement(source_position, true,
        ocean.native_clipmap.zw * units_per_meter);
    let world_position = source_position + ocean_sample.xyz * units_per_meter;
    wp_output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    if (wp_output.clip_position.w > 0.0) {
        
        wp_output.clip_position.z = max(wp_output.clip_position.z, wp_output.clip_position.w * 0.000001);
    }
    wp_output.uv = float2(0.0);
    wp_output.lightmap_uv = float2(0.0);
    wp_output.color = float4(1.0);
    wp_output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, -1.0);
    wp_output.world_position = world_position;
    wp_output.world_normal = float3(0.0, 1.0, 0.0);
    wp_output.shell_kind = 0u;
    wp_output.shell_coverage = 0.0;
    wp_output.ocean_wave_height = ocean_sample.w;
    wp_output.ocean_uv_m = source_position.xz / units_per_meter;
    wp_output.ocean_vertex = 2.0 + ocean.native_detail.w;
    wp_output.pbr_lightgrid_direction = float4(0.0);
    wp_output.pbr_lightgrid_lighting = float4(0.0);
    wp_output.vertex_dlight = float3(0.0);
    wp_output.legacy_dlight_bits = 0u;
    wp_output.baked_sun_fit = float4(0.0);
    return wp_output;
}









[shader("vertex")]
VertexOut vs_sky(VertexIn wp_input, uint instance_index : SV_InstanceID) {
    return sky_vertex(wp_input, instance_index, 0xffffffffu);
}

[shader("vertex")]
VertexOut vs_sky_legacy(VertexIn wp_input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return sky_vertex(wp_input, instance_index, legacy_dlight_surface_id);
}





float sample_cascade_shadow_legacy(VertexOut wp_input, float3 normal, int cascade) {
    let clip = mul(float4(wp_input.world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (
        uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0
        || ndc.z <= 0.0 || ndc.z >= 1.0
    ) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (var y: int = -1; y <= 1; y += 1) {
        for (var x: int = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += wp_compare(shadow_texture, shadow_sampler, uv + offset, cascade, ndc.z - bias);
        }
    }
    return visibility / 9.0;
}

float sample_cascade_shadow_bevy(VertexOut wp_input, float3 normal, int cascade) {
    if (shadow_settings.params.w > 1.5) {
        return sample_dynamic_cascade(wp_input.world_position, normal, cascade);
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[uint(cascade)];
    
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let offset_position = float4(wp_input.world_position + normal_offset + depth_offset, 1.0);
    let clip = mul(offset_position, shadow_settings.view_proj[uint(cascade)]);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    if (any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    return min(sample_shadow_map_bevy_castano(uv, ndc.z, cascade), sample_dynamic_cascade(wp_input.world_position, normal, cascade));
}

float shader_sun_sky_admission(VertexOut wp_input, int cascade) {
    if (shadow_settings.params.w > 1.5) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if (mode < 0.5) {
        return 1.0;
    }
    let clip = mul(float4(wp_input.world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if (clip.w <= 0.0) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;
    
    
    
    
    
    if (any(abs(ndc.xy) > float2(1.0))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(wp_dims(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = wp_load(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = select(bevy_mode, 0.0, 1.0);
    if (abs(sky_depth - clear_depth) < 0.000001) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return select(bevy_mode, select(sky_depth >= receiver_depth - epsilon, 1.0, 0.0), select(sky_depth <= receiver_depth + epsilon, 1.0, 0.0));
}

float cascaded_shadow_visibility(VertexOut wp_input, float3 normal) {
    if (!ENABLE_CASCADED_SHADOWS || camera.render_flags.x != 0u) {
        return 1.0;
    }
    if (shadow_settings.light_direction_enabled.w < 0.5) {
        return 1.0;
    }
    let camera_depth = max(
        dot(
            wp_input.world_position - camera.camera_pos_time.xyz,
            normalize(shadow_settings.camera_forward.xyz)
        ),
        0.0
    );

    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if (camera_depth > shadow_settings.split_depths.x) { cascade = 1; }
    if (camera_depth > shadow_settings.split_depths.y) { cascade = 2; }
    if (camera_depth > shadow_settings.split_depths.z) { cascade = 3; }
    if (cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)]) {
        return 1.0;
    }

    if (bevy_mode) {
        var visibility = sample_cascade_shadow_bevy(wp_input, normal, cascade);
        let next_cascade = cascade + 1;
        if (next_cascade < cascade_count) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if (camera_depth >= next_near_bound) {
                let next_visibility = sample_cascade_shadow_bevy(wp_input, normal, next_cascade);
                visibility = lerp(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        return visibility * shader_sun_sky_admission(wp_input, cascade);
    }

    var visibility = sample_cascade_shadow_legacy(wp_input, normal, cascade);
    if (cascade < 2 && cascade + 1 < cascade_count) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if (blend > 0.0) {
            let next_visibility = sample_cascade_shadow_legacy(wp_input, normal, cascade + 1);
            visibility = lerp(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(wp_input, cascade);
}



float sample_local_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
    if (!ENABLE_LOCAL_SHADOWS || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return 1.0;
    }
    let from_light = world_position - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if (radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if (major_distance <= LOCAL_SHADOW_NEAR) {
        return 1.0;
    }
    let direction = from_light / radial_distance;
    let to_light = -direction;
    let slope = 1.0 - max(dot(normalize(receiver_normal), to_light), 0.0);
    
    
    let biased_distance=max(major_distance-(0.5+1.0*slope),LOCAL_SHADOW_NEAR);
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR) / ((far_plane - LOCAL_SHADOW_NEAR) * biased_distance);
    let helper = select(abs(direction.y) < 0.9, float3(0.0, 1.0, 0.0), float3(1.0, 0.0, 0.0));
    let tangent = normalize(cross(direction, helper));
    let bitangent = normalize(cross(direction, tangent));
    let spread = 1.6 / float(max(lighting_settings.local_shadows.z, 1u));
    let shadow_index = uint(light.shadow.x - 1.0);
    var visibility = 0.0;
    visibility += wp_compare_level(local_shadow_texture, local_shadow_sampler, direction + tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += wp_compare_level(local_shadow_texture, local_shadow_sampler, direction - tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += wp_compare_level(local_shadow_texture, local_shadow_sampler, direction + tangent * spread - bitangent * spread, shadow_index, depth_ref);
    visibility += wp_compare_level(local_shadow_texture, local_shadow_sampler, direction - tangent * spread - bitangent * spread, shadow_index, depth_ref);
    return visibility * 0.25;
}








[[vk::binding(17, 2)]] StructuredBuffer<RasterGlassSlot> raster_glass_slots : register(t17, space2);



float3 sun_shadow_transmission(VertexOut wp_input, float3 normal) {
    if (!ENABLE_CASCADED_SHADOWS) { return float3(1.0); }
    let opaque_visibility = cascaded_shadow_visibility(wp_input, normal);
    if (opaque_visibility <= 0.0 || shadow_settings.params.w > 1.5 || (lighting_settings.feature_flags.z & 0x200u) == 0u) {
        return float3(opaque_visibility);
    }
    let transmission = raster_sun_glass_throughput(wp_input.world_position, normal);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return float3(opaque_visibility) * select(any(transmission < float3(0.995)), float3(1.0, 0.05, 0.8), float3(1.0));
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return float3(opaque_visibility) * (float3(1.0) - transmission);
    }
    return float3(opaque_visibility) * transmission;
}







struct LegacyDynamicLighting {
    float3 diffuse_factor;
    float3 wet_specular;
};








PbrMaterialSample sample_pbr_material(float2 uv) {
    var result: PbrMaterialSample = (PbrMaterialSample)0;
    result.roughness = 0.65;
    result.metallic = 0.0;
    result.ao = 1.0;
    result.dielectric_f0 = float3(0.04);
    result.specular_scale = 1.0;

    let packed_rmo = (material_flags() & MATERIAL_FLAG_PACKED_RMO) != 0u;
    if (packed_rmo && (material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u) {
        
        
        
        let rmo = companion_sample_roughness(uv);
        result.roughness = rmo.r;
        result.metallic = rmo.g;
        result.ao = rmo.b;
        if ((material_flags() & MATERIAL_FLAG_RMO_SPECULAR_ALPHA) != 0u) {
            result.specular_scale = rmo.a;
        }
    } else {
        if ((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u) {
            result.roughness = companion_sample_roughness(uv).r;
        }
        if ((material_flags() & MATERIAL_FLAG_METALLIC_MAP) != 0u) {
            result.metallic = companion_sample_metallic(uv).r;
        }
    }

    if ((material_flags() & MATERIAL_FLAG_SPECULAR_MAP) != 0u) {
        let specular = companion_sample_specular(uv);
        result.dielectric_f0 = clamp(specular.rgb, float3(0.0), float3(1.0));
        
        
        if ((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) == 0u) {
            result.roughness = 1.0 - specular.a;
        }
    }

    if (material.pbr_params0.z >= 0.0) {
        result.roughness = material.pbr_params0.z;
    }
    if (material.pbr_params1.w > 0.5) {
        result.dielectric_f0 = clamp(material.pbr_params1.xyz, float3(0.0), float3(1.0));
    }

    
    
    result.roughness = clamp(result.roughness, 0.02, 1.0);
    result.metallic = clamp(result.metallic, 0.0, 1.0);
    result.ao = clamp(result.ao, 0.0, 1.0);
    return result;
}




















struct BevyIrradianceVolumeSample {
    float3 irradiance;
    float weight;
};

BevyIrradianceVolumeSample bevy_irradiance_volume_light(float3 world_position, float3 N) {
    var result: BevyIrradianceVolumeSample = (BevyIrradianceVolumeSample)0;
    result.irradiance = float3(0.0);
    result.weight = 0.0;
    if (!ENABLE_IRRADIANCE_VOLUME || irradiance_volume_info.volume_enabled_pad.x < 0.5) {
        return result;
    }

    
    
    let probe_space_pos = (mul(float4(world_position, 1.0), irradiance_volume_info.light_from_world)).xyz;
    let falloff = max(irradiance_volume_info.falloff_intensity.xyz, float3(0.0001));
    let axis_weights = clamp(
        (float3(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        float3(0.0),
        float3(1.0)
    );
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if (weight == 0.0) {
        return result;
    }

    
    
    let atlas_resolution = float3(wp_dims(irradiance_volume));
    let resolution = atlas_resolution / float3(1.0, 2.0, 3.0);
    
    
    let stp = clamp(
        (probe_space_pos + float3(0.5)) * resolution,
        float3(0.5),
        resolution - float3(0.5)
    );
    let uvw = stp / atlas_resolution;
    let normal = normalize(N);
    let neg_offset = select(normal < float3(0.0), float3(0.5), float3(0.0));
    let uvw_x = uvw + float3(0.0, neg_offset.x, 0.0);
    let uvw_y = uvw + float3(0.0, neg_offset.y, 1.0 / 3.0);
    let uvw_z = uvw + float3(0.0, neg_offset.z, 2.0 / 3.0);
    let rgb_x = wp_sample_level(irradiance_volume, static_lightgrid_sampler, uvw_x, 0.0).rgb;
    let rgb_y = wp_sample_level(irradiance_volume, static_lightgrid_sampler, uvw_y, 0.0).rgb;
    let rgb_z = wp_sample_level(irradiance_volume, static_lightgrid_sampler, uvw_z, 0.0).rgb;
    let NN = normal * normal;

    
    
    
    
    let weighted = (rgb_x * NN.x + rgb_y * NN.y + rgb_z * NN.z)
        * irradiance_volume_info.falloff_intensity.w * weight;
    result.irradiance = weighted / weight;
    result.weight = weight;
    return result;
}

float3 sample_voxel_gi_volume(float3 world_position, bool area) {
    let grid = (world_position - voxel_gi.origin_enabled.xyz) * voxel_gi.inv_cell.xyz;
    let bounds = voxel_gi.bounds_strength.xyz;
    if (any(grid < float3(-0.5)) || any(grid > bounds - float3(0.5))) {
        return float3(0.0);
    }

    
    
    
    let uvw = (grid + float3(0.5)) / bounds;
    if (area) {
        return wp_sample_level(voxel_gi_area, static_lightgrid_sampler, uvw, 0.0).rgb * 8.0;
    }
    return wp_sample_level(voxel_gi_point, static_lightgrid_sampler, uvw, 0.0).rgb * 8.0;
}

float3 voxel_probe_indirect(VertexOut wp_input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
    if (!ENABLE_VOXEL_GI
        || camera.render_flags.x != 0u
        || voxel_gi.origin_enabled.w < 0.5) {
        return float3(0.0);
    }

    var n = normalize(wp_input.world_normal);
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if (ENABLE_PBR) {
        let surface = pbr_surface_for_path(wp_input, albedo, uv, weather, shared_frame, shared_surface);
        n = surface.n;
        if ((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u) {
            diffuse_weight = 1.0 - surface.metallic;
            ambient_occlusion = surface.ao;
        }
    }
    let sample_position = wp_input.world_position + n * voxel_gi.inv_cell.w * 0.72;
    
    
    
    let irradiance = sample_voxel_gi_volume(sample_position, false)
        + sample_voxel_gi_volume(sample_position, true);
    return irradiance * albedo * diffuse_weight * ambient_occlusion * voxel_gi.bounds_strength.w;
}





float4 apply_legacy_fog(float4 color, float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5) {
        return color;
    }
    
    
    
    
    if (surface_fog.flags.z > 1.5 || surface_fog.flags.y < -0.5) {
        
        
        
        
        if (surface_fog.flags.x > 0.5 && surface_fog.flags.y >= -0.5) {
            return color;
        }
        if ((map_has_authored_fog && !has_map_fog)
            || (!map_has_authored_fog && !has_override)) {
            return color;
        }
        let fog = legacy_fog_color_amount(world_position);
        return float4(color.rgb * (1.0 - fog.a), color.a);
    }
    
    
    if (drawfog_mode < 1.5) {
        return color;
    }
    
    
    
    
    
    if (drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog) {
        return color;
    }
    
    
    if (map_has_authored_fog && !has_map_fog) {
        return color;
    }
    if (!map_has_authored_fog && !has_override) {
        return color;
    }
    
    
    
    var fog_color = select(has_map_fog, legacy_authored_fog_color(surface_fog.color_depth.rgb), float3(0.55, 0.62, 0.70));
    
    
    
    if (surface_fog.flags.y > 1.5) {
        fog_color = float3(1.0);
    } else if (surface_fog.flags.y > 0.5) {
        fog_color = float3(0.0);
    }
    let authored_depth = select(has_map_fog, surface_fog.color_depth.a, 1024.0);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = select(has_override, legacy_fog.values.y, 1.0);
    
    
    let global_map_amount = 1.0 - exp(
        -5.5412635 * authored_scale * forward_normalized * forward_normalized
    );
    let local_map_amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
    let map_amount = select(surface_fog.flags.x > 0.5, clamp(global_map_amount, 0.0, 1.0), local_map_amount);
    
    
    let manual_amount = 1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26);
    let amount = select(has_map_fog, map_amount, clamp(manual_amount, 0.0, 1.0));
    return float4(lerp(color.rgb, fog_color, amount), color.a);
}











float4 legacy_separate_fog(float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5 || drawfog_mode < 0.5) {
        return float4(0.0);
    }
    
    if (surface_fog.flags.z > 1.5) {
        return float4(0.0);
    }
    if (map_has_authored_fog && !has_map_fog) {
        return float4(0.0);
    }
    if (!map_has_authored_fog && !has_override) {
        return float4(0.0);
    }
    
    
    
    let geometry = surface_fog.flags.x < 0.5 || surface_fog.flags.w < 0.5;
    let legacy1_geometry = drawfog_mode < 1.5 && geometry;
    let legacy2_geometry = drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog
        && geometry;
    let separate_pass = legacy1_geometry || legacy2_geometry;
    if (!separate_pass) {
        return float4(0.0);
    }
    return legacy_fog_color_amount(world_position);
}



float4 legacy_fog_color_amount(float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let drawfog_mode = legacy_fog.values.w;
    let fog_color = select(has_map_fog, legacy_authored_fog_color(surface_fog.color_depth.rgb), float3(0.55, 0.62, 0.70));
    let authored_depth = select(has_map_fog, surface_fog.color_depth.a, 1024.0);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = select(has_override, legacy_fog.values.y, 1.0);

    var amount = 0.0;
    if (has_map_fog) {
        if (surface_fog.flags.x > 0.5) {
            if (drawfog_mode >= 1.5) {
                
                
                
                let scaled = forward_normalized * authored_scale;
                amount = clamp(1.0 - exp(-5.5412635 * scaled * scaled), 0.0, 1.0);
            } else {
                
                
                amount = openjk_global_fog_alpha(forward_normalized * authored_scale);
            }
        } else {
            
            
            amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
        }
    } else {
        amount = clamp(
            1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26),
            0.0,
            1.0
        );
    }
    return float4(fog_color, amount);
}





float4 apply_ocean_legacy_fog(float4 color, float3 world_position) {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5 || drawfog_mode < 0.5) {
        return color;
    }
    if (map_has_authored_fog && !has_map_fog) {
        return color;
    }
    if (!map_has_authored_fog && !has_override) {
        return color;
    }
    
    
    let fog = legacy_fog_color_amount(world_position);
    return float4(lerp(color.rgb, fog.rgb, fog.a), color.a);
}





float4 ocean_cubic_weights(float a) {
    let a2 = a*a;
    let a3 = a2*a;
    return float4(
        -a3 + a2*3.0 - a*3.0 + 1.0,
        a3*3.0 - a2*6.0 + 4.0,
        -a3*3.0 + a2*3.0 + a*3.0 + 1.0,
        a3
    ) / 6.0;
}



float4 ocean_texture_bicubic(float3 coords) {
    let dims_u = wp_dims(ocean_normal, 0);
    let dims = float2(float(dims_u.x), float(dims_u.y));
    let dims_inv = float2(1.0) / dims;
    let uv_texel = coords.xy * dims + float2(0.5);
    let fuv = frac(uv_texel);
    let wx = ocean_cubic_weights(fuv.x);
    let wy = ocean_cubic_weights(fuv.y);
    let g = float4(
        wx.x + wx.y,
        wx.z + wx.w,
        wy.x + wy.y,
        wy.z + wy.w
    );
    let base = floor(uv_texel);
    let h = float4(
        wx.y / max(g.x, 1e-8) - 1.5 + base.x,
        wx.w / max(g.y, 1e-8) + 0.5 + base.x,
        wy.y / max(g.z, 1e-8) - 1.5 + base.y,
        wy.w / max(g.w, 1e-8) + 0.5 + base.y
    ) * float4(dims_inv.x, dims_inv.x, dims_inv.y, dims_inv.y);
    let w = float2(
        g.x / max(g.x + g.y, 1e-8),
        g.z / max(g.z + g.w, 1e-8)
    );
    let layer = int(coords.z);
    let bottom = lerp(wp_sample_level(ocean_normal, ocean_sampler, float2(h.y, h.w), layer, 0.0), wp_sample_level(ocean_normal, ocean_sampler, float2(h.x, h.w), layer, 0.0), w.x);
    let top = lerp(wp_sample_level(ocean_normal, ocean_sampler, float2(h.y, h.z), layer, 0.0), wp_sample_level(ocean_normal, ocean_sampler, float2(h.x, h.z), layer, 0.0), w.x);
    return lerp(bottom, top, w.y);
}

float ocean_smith_masking_shadowing(float cos_theta, float alpha) {
    let safe_sin = sqrt(max(1.0 - cos_theta*cos_theta, 1e-8));
    let a = cos_theta / max(alpha * safe_sin, 1e-8);
    let a_sq = a*a;
    return select(a < 1.6, (1.0 - 1.259*a + 0.396*a_sq) / max(3.535*a + 2.181*a_sq, 1e-8), 0.0);
}

float ocean_ggx_distribution(float cos_theta, float alpha) {
    let a_sq = alpha*alpha;
    let d = 1.0 + (a_sq - 1.0) * cos_theta * cos_theta;
    return a_sq / max(3.14159265359 * d*d, 1e-8);
}





float3 ocean_environment(VertexOut wp_input, float3 n, float3 view_dir, float ibl_roughness) {
    if (ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.z > 0.5) {
        let slot = planar_slot_for_surface(wp_input, false);
        if (slot >= 0) {
            let tilt = n - float3(0.0, sign(n.y), 0.0);
            let perturb = (mul(float4(tilt, 0.0), camera.view_proj)).xy * float2(1.0,-1.0);
            let offset = clamp(perturb, float2(-1.0), float2(1.0)) * planar_reflection.viewport.xy * ocean_optics.params.y;
            return sample_planar_reflection(wp_input.clip_position.xy + offset, slot, ibl_roughness > 0.25).rgb;
        }
    }
    if (ENABLE_PBR && (lighting_settings.feature_flags.w & 256u) != 0u && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u) {
        let reflection = reflect(-view_dir, n);
        let jka_reflection = normalize(float3(reflection.x, -reflection.z, reflection.y));
        let mip_count = max(wp_levels(reflection_probe_texture), 1u);
        let lod = clamp(ibl_roughness, 0.0, 1.0) * float(mip_count - 1u);
        return wp_sample_level(reflection_probe_texture, reflection_probe_sampler, jka_reflection, lod).rgb;
    }
    if ((lighting_settings.feature_flags.w & 255u) >= 1u && ocean.sky_ambient.w > 0.5) {
        return sample_map_sky_renderer(reflect(-view_dir, n), ibl_roughness);
    }
    return float3(0.0);
}

float3 ocean_dynamic_lighting(VertexOut wp_input, float3 n, float3 view_dir, float3 albedo, float roughness) {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }
    let cluster = cluster_for_fragment(wp_input);
    var illumination = float3(0.0);
    let f0 = float3(0.02);
    for (var i = 0u; i < min(cluster.count, 32u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        if (!direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - wp_input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            continue;
        }
        let l = delta / distance_to_light;
        let ndotl = max(dot(n, l), 0.0);
        let h = normalize(view_dir + l);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            illumination += albedo
                * light.color_intensity.rgb
                * light_scalar
                * emitter_visibility(light, l)
                * local_light_shadow_rgb(light, wp_input.world_position, n);
            continue;
        }
        if (ndotl <= 0.0) {
            continue;
        }
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emitter_visibility(light, l)
            * local_light_shadow_rgb(light, wp_input.world_position, n)
            * local_light_surface_scale(light);
        let ndf = distribution_ggx(n, h, roughness);
        let g = geometry_smith(n, view_dir, l, roughness);
        let f = fresnel_schlick(max(dot(h, view_dir), 0.0), f0);
        let ndotv = max(dot(n, view_dir), 1e-4);
        let specular = (ndf * g / max(4.0 * ndotv * ndotl, 1e-4)) * f;
        let diffuse = (float3(1.0) - f) * albedo / 3.14159265359;
        illumination += (diffuse + specular) * radiance * ndotl;
    }
    return illumination;
}

float3 ocean_indirect_lighting(VertexOut wp_input, float3 n, float3 albedo) {
    
    var indirect = albedo * ocean.sky_ambient.rgb * 0.68;

    
    
    
    if (ENABLE_IRRADIANCE_VOLUME && irradiance_volume_info.volume_enabled_pad.x > 0.5) {
        let probe = bevy_irradiance_volume_light(wp_input.world_position, n);
        if (probe.weight > 0.0) {
            indirect = probe.irradiance * albedo;
        }
    }

    
    
    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 0.5 && camera.render_flags.x == 0u) {
        let sample_position = wp_input.world_position + n * voxel_gi.inv_cell.w * 0.72;
        let gi = sample_voxel_gi_volume(sample_position, false)
            + sample_voxel_gi_volume(sample_position, true);
        indirect += gi * albedo * voxel_gi.bounds_strength.w;
    }
    return indirect;
}



float3 ocean_authored_blend_factor(uint id, float4 src, float4 dst) {
    switch (id) {
        case 0u: { return float3(0.0); }
        case 1u: { return float3(1.0); }
        case 2u: { return src.rgb; }
        case 3u: { return float3(1.0)-src.rgb; }
        case 4u: { return float3(src.a); }
        case 5u: { return float3(1.0-src.a); }
        case 6u: { return dst.rgb; }
        case 7u: { return float3(1.0)-dst.rgb; }
        case 8u: { return float3(dst.a); }
        case 9u: { return float3(1.0-dst.a); }
        default: { return float3(min(src.a,1.0-dst.a)); }
    }
}

float3 ocean_authored_blend(float4 src, float4 dst, uint2 factors) {
    return src.rgb * ocean_authored_blend_factor(factors.x,src,dst)
        + dst.rgb * ocean_authored_blend_factor(factors.y,src,dst);
}




float ocean_windrow_lod(uint index, uint live_offset, float middle, float far) {
    if (far >= 1.0) {return ocean_windrow_far[index];}
    if (middle >= 1.0 && far <= 0.0) {return ocean_windrow_medium[index];}
    if (middle <= 0.0) {return ocean_windrow[live_offset+index];}
    if (far > 0.0) {return lerp(ocean_windrow_medium[index], ocean_windrow_far[index], far);}
    return lerp(ocean_windrow[live_offset+index], ocean_windrow_medium[index], middle);
}






float4 ocean_underwater_mirror(float3 world, float3 n, float3 view_dir) {
    if (ocean.hybrid_eye.z < 0.5) { return float4(0.0); }
    let direction = reflect(-view_dir, n);
    
    if (direction.y > -1e-3) { return float4(0.0); }
    let eye = camera.camera_pos_time.xyz;
    let forward = camera.camera_forward.xyz;
    let dims = float2(wp_dims(ocean_scene));
    let units = max(ocean.ocean_info.z, 1.0);
    let limit = 100.0 * units;
    var previous = 0.5;
    for (var i = 1u; i <= 24u; i += 1u) {
        let fraction = float(i) / 24.0;
        let along = max(fraction * fraction * limit, 1.0);
        let wp_point = world + direction * along;
        let clip = mul(float4(wp_point, 1.0), camera.view_proj);
        if (clip.w <= 1e-4) { break; }
        let uv = float2(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
        if (any(uv < float2(0.002)) || any(uv > float2(0.998))) { break; }
        let scene = wp_load(ocean_scene_depth, int2(uv * dims), 0).r;
        if (scene < 999999.0 && dot(wp_point - eye, forward) >= scene) {
            var low = previous;
            var high = along;
            for (var s = 0u; s < 5u; s += 1u) {
                let middle = (low + high) * 0.5;
                let probe = world + direction * middle;
                let c = mul(float4(probe, 1.0), camera.view_proj);
                let u = float2(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
                let d = wp_load(ocean_scene_depth, int2(clamp(u, float2(0.0), float2(0.999)) * dims), 0).r;
                if (d < 999999.0 && dot(probe - eye, forward) >= d) { high = middle; } else { low = middle; }
            }
            let hit = world + direction * high;
            let c = mul(float4(hit, 1.0), camera.view_proj);
            let hit_uv = clamp(float2(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5), float2(0.0), float2(0.999));
            let receiver = wp_load(ocean_scene_depth, int2(hit_uv * dims), 0).r;
            
            if (receiver >= 999999.0 || abs(dot(hit - eye, forward) - receiver) > max(0.15 * units, receiver * 0.005)) {
                return float4(0.0);
            }
            let edge = min(min(hit_uv.x, hit_uv.y), min(1.0 - hit_uv.x, 1.0 - hit_uv.y));
            return float4(wp_sample_level(ocean_scene, ocean_scene_sampler, hit_uv, 0.0).rgb, smoothstep(0.02, 0.08, edge));
        }
        previous = along;
    }
    return float4(0.0);
}

float4 ocean_surface_sample(VertexOut wp_input, bool below) {
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let world_m = wp_input.ocean_uv_m;
    
    let dist = distance(wp_input.world_position, camera.camera_pos_time.xyz) / units_per_meter;
    let map_size = ocean.ocean_info.y;

    
    
    
    
    
    let metres_per_pixel = max(length(ddx(world_m)), length(ddy(world_m)));

    
    
    
    
    
    let visual_mode = ocean.appearance_c.x;
    let tuned_foam_detail = max(ocean.appearance_a.x, select(visual_mode > 0.5, 1.0, 0.0));
    
    
    let tuned_foam_activity = ocean.appearance_a.y;
    let tuned_foam_gain = max(ocean.appearance_a.z,
        select(visual_mode > 0.5, select(visual_mode < 1.5, 1.15, 1.35), 0.0));

    
    
    
    var gradient_foam = float3(0.0);
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let coords = float3(world_m * float2(1.0,-1.0) * scale.xy, float(i));
        let texels_per_metre = map_size * max(scale.x, scale.y);
        let texels_per_pixel = metres_per_pixel * texels_per_metre;
        let cascade_weight = 1.0 - smoothstep(0.75, 2.25, texels_per_pixel);
        let detail_mode = tuned_foam_detail;
        if ((cascade_weight > 0.001 || detail_mode > 0.5)
            && (abs(scale.w) > 0.0 || ocean.foam_color.a > 0.5)) {
            let bilinear_weight = min(1.0, map_size * min(scale.x, scale.y) * 0.1);
            var wp_sample_value = float4(0.0);
            if (bilinear_weight >= 0.94 || (texels_per_pixel >= 0.70 && detail_mode < 1.5)) {
                wp_sample_value = wp_sample_level(ocean_normal, ocean_sampler, coords.xy, int(i), 0.0);
            } else {
                let bicubic = ocean_texture_bicubic(coords);
                if (bilinear_weight <= 0.01) {
                    wp_sample_value = bicubic;
                } else {
                    let bilinear = wp_sample_level(ocean_normal, ocean_sampler, coords.xy, int(i), 0.0);
                    wp_sample_value = lerp(bicubic, bilinear, bilinear_weight);
                }
            }
            
            
            let normal_weight = select(detail_mode > 1.5, 1.0, cascade_weight);
            let foam_weight = select(detail_mode > 0.5, 1.0, cascade_weight);
            gradient_foam += float3(wp_sample_value.x * scale.w * normal_weight,
                -wp_sample_value.y * scale.w * normal_weight, wp_sample_value.w * foam_weight);
        }
    }

    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    gradient_foam = float3(gradient_foam.xy + ocean.swell.xy * ocean.swell.w * ocean.swell.z * cos(phase), gradient_foam.z);
    let wave_activity = select(ocean.authored_plane.w > 0.5, ocean.spray_planes[0].y, 1.0);
    
    
    let foam_gain = select(ocean.authored_plane.w > 0.5, ocean.spray_planes[0].w, 1.0);
    let raw_foam = gradient_foam.z;
    let activity_mode = tuned_foam_activity;
    let activity_gate = select(activity_mode >= 1.5, 1.0, wave_activity);
    let heuristic_gate = select(activity_mode == 1.0 || activity_mode >= 2.5, 1.0, foam_gain);
    gradient_foam = float3(gradient_foam.xy, raw_foam * activity_gate * heuristic_gate);
    
    let breaker_foam = smoothstep(0.0, 1.0, gradient_foam.z * 0.75 * tuned_foam_gain);
    var windrow_foam = 0.0;
    if (ocean.surface.w > 0.5 && dist < 180.0 && metres_per_pixel < 0.75) {
        let windrow_uv = frac(world_m / max(ocean.ocean_info.w, 1.0));
        let windrow_layer = uint(clamp(ocean.clipmap.w, 0.0, 1.0) + 0.5);
        let windrow_size = 256u;
        let windrow_cells = windrow_size * windrow_size;
        let p = windrow_uv * float(windrow_size) - float2(0.5);
        let base = int2(floor(p));
        let f = frac(p);
        let n = int(windrow_size);
        let x0 = uint((base.x % n + n) % n);
        let y0 = uint((base.y % n + n) % n);
        let x1 = (x0 + 1u) % windrow_size;
        let y1 = (y0 + 1u) % windrow_size;
        let offset = windrow_layer * windrow_cells;
        var mid_lod = 0.0;
        var far_lod = 0.0;
        if (ocean.appearance_c.y > 0.5) {
            let half_cells=select(ocean.authored_plane.w > 0.5, max(ocean.authored_plane.y,1.0), 128.0);
            let spacing=ocean.appearance_c.z;
            let world_pos=world_m*units_per_meter;
            let radius=max(abs(world_pos.x-ocean.clipmap.x),abs(world_pos.y-ocean.clipmap.y));
            let near_seam=half_cells*spacing*2.0;
            let middle_seam=half_cells*spacing*4.0;
            mid_lod=smoothstep(near_seam,near_seam+spacing*16.0,radius);
            far_lod=smoothstep(middle_seam,middle_seam+spacing*32.0,radius);
        }
        let a = ocean_windrow_lod(y0*windrow_size + x0,offset,mid_lod,far_lod);
        let b = ocean_windrow_lod(y0*windrow_size + x1,offset,mid_lod,far_lod);
        let c = ocean_windrow_lod(y1*windrow_size + x0,offset,mid_lod,far_lod);
        let d = ocean_windrow_lod(y1*windrow_size + x1,offset,mid_lod,far_lod);
        let transported = lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y);
        
        
        windrow_foam = smoothstep(0.08, 0.72, transported) * exp(-dist*0.0022);
    }
    windrow_foam *= activity_gate * heuristic_gate;
    
    
    let foam_factor = (1.0 - (1.0-breaker_foam) * (1.0-windrow_foam)) * ocean.foam_color.a;
    
    
    if (ocean.appearance_b.w > 0.5) {
        let debug_foam = select(ocean.appearance_b.w >= 1.5, select(ocean.appearance_b.w >= 2.5, foam_factor, gradient_foam.z), raw_foam);
        return float4(float3(clamp(debug_foam, 0.0, 1.0)), 1.0);
    }
    
    
    
    let normal_floor = select(tuned_foam_detail > 1.5, 0.4 * ocean.surface.y, 0.015);
    let normal_fade = lerp(normal_floor, ocean.surface.y, exp(-dist*0.0175));
    let interaction_plane = select(ocean.authored_plane.w > 0.5, ocean.spray_planes[0].x, ocean.authored_plane.y);
    let interaction = sample_ocean_interaction(float3(world_m.x*units_per_meter, interaction_plane, world_m.y*units_per_meter));
    if (interaction.w > 0.5) {
        return float4(0.08+max(-interaction.x,0.0)*0.4,
            0.08+length(interaction.yz)*2.0, 0.08+max(interaction.x,0.0)*0.4, 1.0);
    }
    
    let interaction_lod = 1.0-smoothstep(0.75,2.0,metres_per_pixel/(4.0/units_per_meter));
    var n = normalize(float3(-gradient_foam.x*normal_fade-interaction.y*interaction_lod,
        1.0, -gradient_foam.y*normal_fade-interaction.z*interaction_lod));
    let coastal=sample_coastal(float3(world_m.x*units_per_meter,interaction_plane,world_m.y*units_per_meter));
    n=normalize(lerp(n, normalize(float3(-coastal.slope.x-interaction.y*interaction_lod,
        1.0,-coastal.slope.y-interaction.z*interaction_lod)), coastal.field.w));
    let view_dir = normalize(camera.camera_pos_time.xyz - wp_input.world_position);
    n = select(below, -n, n);
    let dot_nv = max(dot(n, view_dir), 2e-5);
    let authored_water = material.ocean_color.a >= 0.0;
    let roughness = clamp(select(authored_water && material.ocean_material.w >= 0.0 && ocean.authored_plane.z < 0.5, material.ocean_material.w, ocean.surface.x), 0.001, 1.0);
    
    var fresnel = water_fresnel(dot_nv, roughness);
    if (authored_water && material.ocean_material.x >= 0.0) {
        let f0 = clamp(dot(material.ocean_material.rgb, float3(1.0/3.0)), 0.0, 1.0);
        fresnel = f0 + (1.0-f0)*pow(1.0-dot_nv, 5.0);
    }
    
    if (below && 1.333 * 1.333 * (1.0 - dot_nv * dot_nv) > 1.0) { fresnel = 1.0; }

    
    
    
    let ibl_roughness = clamp((1.0 - fresnel) * foam_factor + 0.4, 0.0, 1.0);

    
    
    
    let light_dir = normalize(-ocean.sun_direction_intensity.xyz);
    let sun_radiance = ocean.sun_color.rgb * ocean.sun_direction_intensity.w * ocean.appearance_b.z;
    let halfway = normalize(light_dir + view_dir);
    let dot_nl = max(dot(n, light_dir), 2e-5);
    let light_mask = ocean_smith_masking_shadowing(roughness, dot_nv);
    let view_mask = ocean_smith_masking_shadowing(roughness, dot_nl);
    let microfacet_distribution = ocean_ggx_distribution(max(dot(n, halfway), 0.0), roughness);
    let geometric_attenuation = 1.0 / (1.0 + light_mask + view_mask);
    var attenuation = float3(1.0);
    if (ENABLE_CASCADED_SHADOWS && shadow_settings.light_direction_enabled.w > 0.5) {
        attenuation = sun_shadow_transmission(wp_input, n);
    }
    let specular = sun_radiance * (fresnel * microfacet_distribution * geometric_attenuation /
        (4.0 * dot_nv + 0.1) * attenuation);

    let sss_modifier = float3(0.9, 1.15, 0.85);
    let sss_height = max(0.0, wp_input.ocean_wave_height + 2.5)
        * pow(max(dot(light_dir, -view_dir), 0.0), 4.0)
        * pow(0.5 - 0.5 * dot(light_dir, n), 3.0);
    let sss_near = 0.5*pow(dot_nv, 2.0);
    let lambertian = 0.5*dot_nl;
    let water_diffuse = (sss_height + sss_near) * sss_modifier / (1.0 + light_mask) + float3(lambertian);
    
    
    
    
    
    
    let foam_color = ocean.foam_color.rgb * ocean.appearance_b.y;
    let foam_diffuse = select(visual_mode > 0.5, float3(1.0), foam_color);
    let direct_diffuse = lerp(water_diffuse, foam_diffuse, foam_factor)
        * (1.0 - fresnel) * attenuation * sun_radiance;

    
    
    let default_water_color = float3(0.010022826, 0.01960665, 0.02721178);
    var body_color = select(authored_water && ocean.authored_plane.w < 0.5, material.ocean_color.rgb * ocean.water_color.rgb / default_water_color, ocean.water_color.rgb);
    if (ocean.appearance_b.x == 1.0 || ocean.appearance_b.x >= 2.5) {
        body_color = ocean.water_color.rgb;
    }
    
    
    
    var body_opacity = select(authored_water, material.ocean_color.a, 0.0);
    
    
    
    
    
    
    if (authored_water && (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        body_color *= clamp(wave_value(material.wave_funcs.x, material.wave_rgb, shader_stage_time()), 0.0, 1.0);
    }
    if (authored_water && (material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        body_opacity *= clamp(wave_value(material.wave_funcs.y, material.wave_alpha, shader_stage_time()), 0.0, 1.0);
    }
    let albedo = lerp(body_color, foam_color, foam_factor);
    let environment = ocean_environment(wp_input, n, view_dir, ibl_roughness);
    
    
    var below_environment = environment;
    if (below) {
        let mirror = ocean_underwater_mirror(wp_input.world_position, n, view_dir);
        below_environment = lerp(environment, mirror.rgb, mirror.a);
    }
    let indirect = ocean_indirect_lighting(wp_input, n, albedo);
    let local_lights = ocean_dynamic_lighting(wp_input, n, view_dir, albedo, roughness);

    let dims = float2(wp_dims(ocean_scene));
    let uv = wp_input.clip_position.xy / dims;
    let water_depth = dot(wp_input.world_position - camera.camera_pos_time.xyz, camera.camera_forward.xyz);
    let undistorted_depth = wp_load(ocean_scene_depth, int2(wp_input.clip_position.xy), 0).r;
    
    
    
    
    
    let sky_transmission_below = below && undistorted_depth >= 999999.0;
    let thickness = max(undistorted_depth - water_depth, 0.0);
    let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
    let tilt = n - float3(0.0, select(below, -1.0, 1.0), 0.0);
    let screen_normal = (mul(float4(tilt, 0.0), camera.view_proj)).xy * float2(1.0,-1.0);
    let offset = clamp(screen_normal, float2(-1.0), float2(1.0)) * ocean_optics.params.y * edge * min(thickness / 64.0, 1.0);
    var refracted_uv = clamp(uv + offset, 0.5/dims, 1.0-0.5/dims);
    if (dist < 180.0 && metres_per_pixel < 0.75) {
        let sample_depth = wp_load(ocean_scene_depth, int2(refracted_uv*dims), 0).r;
        if (sample_depth <= water_depth + 1.0) { refracted_uv = uv; }
    } else {
        
        
        refracted_uv = uv;
    }
    
    
    
    
    let transmission = wp_sample_level(ocean_scene, ocean_scene_sampler, refracted_uv, 0.0).rgb;
    let surface_light = indirect + albedo * direct_diffuse + local_lights;
    
    
    
    
    let opaque_body_test = ocean.appearance_b.x >= 1.5;
    if (opaque_body_test) { body_opacity = max(body_opacity, 0.95); }
    
    
    
    if (visual_mode > 0.5 && ocean.authored_plane.w > 0.5 && !below) {
        body_opacity = max(body_opacity, select(visual_mode > 1.5, 0.72, 0.42));
    }
    
    
    if (sky_transmission_below) { body_opacity = 0.0; }
    var body_transmission = lerp(transmission, surface_light, clamp(body_opacity, 0.0, 1.0));
    
    
    let authored_blend = authored_water && material.ocean_waves.z > 0.0
        && !opaque_body_test && !sky_transmission_below;
    let factors = uint2(uint(max(material.ocean_waves.z-1.0,0.0)),uint(material.ocean_waves.w));
    var stage = float4(0.0);
    if (authored_blend) {
        
        
        let tint = body_color / max(material.ocean_color.rgb,float3(0.0001));
        stage = float4(material.ocean_blend_color.rgb*tint,body_opacity);
        body_transmission = ocean_authored_blend(stage,float4(transmission,1.0),factors);
    }
    
    let glossy = 1.0 - foam_factor;
    var color = body_transmission * (1.0-fresnel) * (1.0-foam_factor)
        + surface_light * foam_factor + (specular + environment * fresnel) * glossy;
    if (below) {
        
        let ratios = float3(38.0/7.5, 38.0/22.0, 1.0);
        let t = exp2(-4.321928 * ratios * length(wp_input.world_position-camera.camera_pos_time.xyz) / max(ocean_optics.fog.w, 1.0));
        let depth = max(wp_input.world_position.y-camera.camera_pos_time.y, 0.0);
        let ambient = ocean_optics.fog.rgb * exp2(-4.321928 * ratios * depth / max(ocean_optics.params.x, 1.0));
        var below_body = lerp(transmission, surface_light * t + ambient * (1.0-t), clamp(body_opacity, 0.0, 1.0));
        if (authored_blend) {
            below_body = ocean_authored_blend(float4(stage.rgb*t,stage.a),float4(transmission,1.0),factors);
        }
        color = below_body * (1.0-fresnel) * (1.0-foam_factor)
            + (surface_light * foam_factor + (specular + below_environment * fresnel) * glossy) * t
            + ambient * (1.0-t) * (fresnel + (1.0-fresnel)*foam_factor);
    }
    return float4(color, 1.0);
}
















float3 remove_baked_sun(float3 lightmap, float flux, VertexOut wp_input) {
    if (!ENABLE_BAKED_SUN_RELIGHT) { return lightmap; }
    
    if (lighting_settings.baked_sun_debug_mode.y != 0u && wp_input.baked_sun_fit.z == 4.0 && wp_input.shell_kind == 0u) { return baked_indirect_tone(lightmap); }
    if (wp_input.baked_sun_fit.z == 4.0) { return sample_authored_baked_sun(lightmap, wp_input); }
    
    
    if ((lighting_settings.baked_sun_debug_mode.z & 16u) != 0u) { return baked_indirect_tone(lightmap); }
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    let old_facing = max(dot(normalize(wp_input.world_normal), toward_old), 0.0);
    let fit_kind = uint(wp_input.baked_sun_fit.z + 0.5);
    var visibility = select(fit_kind == 3u, 0.0, 1.0);
    let shadow_map_requested = lighting_settings.original_sun_shadow_params.x > 0.5;
    let shadow_map_ready = lighting_settings.original_sun_shadow_params.z > 0.5;
    if (shadow_map_requested && fit_kind == 0u) {
        
        
        visibility = 0.0;
        if (shadow_map_ready) {
            visibility = original_sun_visibility(wp_input, wp_input.world_normal);
        }
    }
    let sun_rgb = max(lighting_settings.baked_sun_radiance.rgb, float3(0.0)) * old_facing;
    let sun_y = baked_luminance(sun_rgb);
    let y = baked_luminance(lightmap);
    var removed_y = 0.0;
    if (old_facing > 0.0 && sun_y > 0.00001 && visibility > 0.0 && strength > 0.0) {
        
        
        
        
        
        
        let budget = y * lighting_settings.baked_indirect_adjust.w;
        let sun_unit = sun_rgb / sun_y;
        let channel_budget = min(
            min(lightmap.r / max(sun_unit.r, 0.001), lightmap.g / max(sun_unit.g, 0.001)),
            lightmap.b / max(sun_unit.b, 0.001));
        var energy = min(min(sun_y, budget), channel_budget);
        if (fit_kind == 1u) {
            
            
            
            energy = min(channel_budget, min(wp_input.baked_sun_fit.y,
                max(y - wp_input.baked_sun_fit.x, 0.0)));
        }
        removed_y = energy * strength * visibility;
        remaining = max(lightmap - sun_unit * removed_y, float3(0.0));
    }

    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if (debug_mode == 1u) {
        
        
        let removed_fraction = clamp(removed_y / max(y, 0.001), 0.0, 1.0);
        return float3(removed_fraction, removed_fraction * 0.16, 0.0);
    }
    if (debug_mode == 2u) {
        if (old_facing <= 0.0) { return float3(0.02, 0.03, 0.12); }
        if (!shadow_map_requested) { return float3(1.0, 0.45, 0.02); }
        if (shadow_map_requested && !shadow_map_ready) { return float3(0.1, 0.2, 1.0); }
        var shown_visibility = visibility;
        if (fit_kind == 1u) {
            shown_visibility = clamp((y - wp_input.baked_sun_fit.x) / max(wp_input.baked_sun_fit.y, 0.001), 0.0, 1.0);
        }
        if (shown_visibility <= 0.001) { return float3(1.0, 0.03, 0.02); }
        return float3(0.02, shown_visibility, 0.03);
    }
    
    
    remaining = baked_indirect_tone(remaining);
    return remaining;
}





float4 shade_surface(VertexOut vertex, bool front) {
    var wp_input = vertex;
    let classic_flags = select(ENABLE_CLASSIC_RENDER_FLAGS, camera.render_flags.z, 0u);
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let ninja_snow = ENABLE_SURFACE_DEFORMATION && !classic_lightmap_only &&
        ninja_snow_receiver_active(wp_input.shell_kind, material_flags_w(), material_tc_gen(), material_flags());
    var snow = NinjaSnowShading(float3(1.0), wp_input.world_normal, 1.0);
    if (ninja_snow) {
        snow = ninja_snow_material(wp_input.world_position, wp_input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        wp_input.world_normal = snow.normal;
    }
    let explicit_lightmap_stage = (material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material_flags() & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;
    let vertex_baked_pbr = opaque_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
    if (ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, wp_input.world_position) + camera.clip_plane.w < 0.0) {
        discard;
    }
    
    if (wp_input.ocean_vertex > 0.5) {
        if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
            return float4(float3(0.035) + runtime_dynamic_light_debug(wp_input), 1.0);
        }
        let units_per_meter = max(ocean.ocean_info.z, 0.001);
        let coastal=sample_coastal(float3(wp_input.ocean_uv_m.x*units_per_meter,
            ocean.spray_planes[0].x,wp_input.ocean_uv_m.y*units_per_meter));
        if (coastal.field.w>0.999 && coastal.field.y<0.02) {discard;}
        if (!ocean_mask_contains(int(round(wp_input.ocean_vertex)) - 2, wp_input.ocean_uv_m * units_per_meter)) {
            discard;
        }
        
        
        
        let ocean_color = ocean_surface_sample(wp_input, !front);
        
        if (ENABLE_LEGACY_FOG && ocean.appearance_b.w < 0.5) {
            return apply_ocean_legacy_fog(ocean_color, wp_input.world_position);
        }
        return ocean_color;
    }
    
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(select(encoded_tint, float3(1.0), material.color.rgb), material.color.a);
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * wp_input.color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = float4(
            stage_color.rgb * (float3(1.0) - wp_input.color.rgb),
            stage_color.a,
        );
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * wp_input.color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - wp_input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { stage_color = float4(stage_color.rgb * wp_input.color.rgb, stage_color.a); }
    if (ENABLE_BAKED_SUN_RELIGHT && (material_flags_w() & MATERIAL_FLAG_SKY_OVERLAY) != 0u
        && (lighting_settings.baked_sun_debug_mode.w & (1u << 8u)) != 0u) {
        
        stage_color = float4(stage_color.rgb * baked_sky_overlay_gain(wp_input.lightmap_uv), stage_color.a);
    }

    let authored_planar = ENABLE_PLANAR_REFLECTIONS && (material_flags() & MATERIAL_FLAG_PLANAR_REFLECTION) != 0u;
    let tcgen_environment = material_tc_gen() == 3u;
    let environment_mode = ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.w > 0.5;
    
    
    
    
    
    
    
    let authored_environment_effect = (material_flags_w() & MATERIAL_FLAG_AUTHORED_ENVIRONMENT) != 0u;
    let promoted_environment = tcgen_environment && environment_mode && !authored_environment_effect;
    let planar_candidate = authored_planar || promoted_environment;
    let planar_debug_surface = (material_flags() & MATERIAL_FLAG_PLANAR_DEBUG) != 0u || promoted_environment;
    var planar_debug_mode = 0u;
    if (ENABLE_PLANAR_DEBUG) {
        planar_debug_mode = uint(planar_reflection.debug.x + 0.5);
    }
    var planar_slot = -1;
    if (ENABLE_PLANAR_REFLECTIONS) {
        planar_slot = planar_slot_for_surface(wp_input, promoted_environment);
    }
    let selected_plane = planar_slot >= 0;

    
    
    
    if (planar_debug_mode == 1u && planar_debug_surface) {
        let candidate_color = select(authored_planar, float3(0.05, 0.85, 1.0), float3(1.0, 0.45, 0.05));
        return float4(candidate_color, 1.0);
    }

    
    
    
    if (planar_debug_mode == 2u && planar_debug_surface) {
        let selection_color = select(selected_plane, float3(0.05, 1.0, 0.18), float3(0.95, 0.05, 0.08));
        return float4(selection_color, 1.0);
    }

    let has_pbr_brdf_map = ninja_snow || (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    let static_pbr_path = ENABLE_DELUXE
        && has_pbr_brdf_map
        && classic_flags == 0u
        && (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && wp_input.lightmap_uv.x >= 0.0) || vertex_baked_pbr);
    let reflection_pbr_path = (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u;
    let gi_pbr_path = ENABLE_VOXEL_GI && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u;
    
    
    
    let irradiance_pbr_path = ENABLE_IRRADIANCE_VOLUME
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && wp_input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    let dynamic_pbr_path = has_pbr_brdf_map
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && (ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS);
    let needs_pbr_surface = ENABLE_PBR
        && (static_pbr_path || reflection_pbr_path || gi_pbr_path || irradiance_pbr_path || dynamic_pbr_path);

    let wake_slope = vanilla_wake_slope(wp_input.world_position, material_flags_w(), material_flags(), material_tc_gen());
    wp_input.world_normal = vanilla_wake_normal(wp_input.world_normal, wake_slope);
    var shared_frame = float3x3(
        float3(1.0, 0.0, 0.0),
        float3(0.0, 1.0, 0.0),
        float3(0.0, 0.0, 1.0)
    );
    let needs_shared_frame = (ENABLE_POM && (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) != 0u)
        || (needs_pbr_surface && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u);
    if (PBR_SHARED_TANGENT_FRAME && needs_shared_frame) {
        shared_frame = cotangent_frame(wp_input);
    }
    let surface_uv = vanilla_wake_uv(parallax_uv(wp_input, shared_frame), wake_slope);
    var source_sample = wp_sample(base_texture, base_sampler, surface_uv);
    if (ENABLE_DETAIL_TEXTURES && (material_flags_w() & MATERIAL_FLAG_DETAIL) != 0u) {
        
        
        
        
        
        
        var detail_weight = 1.0;
        if (pbr_settings.deluxe.z > 0.5) {
            let fade_distance = max(pbr_settings.deluxe.w, 1.0);
            let to_surface = wp_input.world_position - camera.camera_pos_time.xyz;
            
            
            let distance_ratio_sq = dot(to_surface, to_surface) / (fade_distance * fade_distance);
            let far_weight = clamp(distance_ratio_sq * distance_ratio_sq, 0.0, 1.0);
            detail_weight = 1.0 - far_weight;
        }

        if (detail_weight > 0.0) {
            let detail_linear = wp_sample(detail_texture, detail_sampler, surface_uv * 8.0).rgb;
            
            
            let lo = detail_linear * 12.92;
            let hi = 1.055 * pow(max(detail_linear, float3(0.0)), float3(1.0 / 2.4)) - 0.055;
            let detail_encoded = select(detail_linear > float3(0.0031308), hi, lo);
            let detail_factor = detail_encoded * 2.0;

            let faded_detail_factor = lerp(float3(1.0), detail_factor, detail_weight);
            source_sample = float4(source_sample.rgb * faded_detail_factor, source_sample.a);
        }
    }

    
    
    
    
    var authored_portal_sample = float4(0.0);
    var authored_portal_sampled = false;
    if (planar_candidate && selected_plane) {
        let debug_raw = planar_debug_mode == 4u || planar_debug_mode == 5u;
        let reflected = sample_planar_reflection(
            wp_input.clip_position.xy,
            planar_slot,
            promoted_environment && !debug_raw
        );
        if (debug_raw) {
            return float4(reflected.rgb, 1.0);
        }
        if (promoted_environment) {
            
            
            
            
            
            
            
            
            let blended_environment = (material_flags() & MATERIAL_FLAG_BLENDED_ENVIRONMENT) != 0u;
            let response = select(blended_environment, source_sample.rgb, float3(1.0));
            source_sample = float4(reflected.rgb * response, source_sample.a);
        } else if (authored_planar && (material_flags_w() & (MATERIAL_FLAG_PLANAR_SRC_ALPHA | MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA)) != 0u) {
            
            
            
            authored_portal_sample = reflected;
            authored_portal_sampled = true;
        } else {
            source_sample = reflected;
        }
    } else if ((planar_debug_mode == 4u || planar_debug_mode == 5u) && planar_debug_surface) {
        return float4(0.95, 0.05, 0.75, 1.0);
    }

    
    
    
    let explicit_lightmap_flux = source_sample.a;
    if (explicit_lightmap_stage) { source_sample.a = 1.0; }

    
    
    if (explicit_lightmap_stage) {
        if (classic_fullbright || (classic_vertex_light && classic_lightmap_only)) {
            source_sample = float4(1.0);
        } else if (classic_vertex_light) {
            source_sample = float4(wp_input.color.rgb, source_sample.a);
        }
    }

    
    
    
    
    if (classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u) {
        if (opaque_stage) {
            source_sample = float4(1.0);
            stage_color = float4(1.0);
        } else {
            discard;
        }
    }

    
    
    
    
    
    
    
    let relight_explicit = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && explicit_lightmap_stage && wp_input.lightmap_uv.x >= 0.0;
    
    let relight_vertex_overlay = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_VERTEX_OVERLAY) != 0u && !explicit_lightmap_stage;
    let relight_vertex_lit = (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u
        && !explicit_lightmap_stage) || relight_vertex_overlay;
    if (relight_explicit || relight_vertex_lit) {
        let baked = light_bsp_surface(select(relight_explicit, source_sample.rgb, wp_input.color.rgb),
            select(relight_explicit, explicit_lightmap_flux, 0.0), wp_input);
        if (lighting_settings.baked_sun_debug_mode.x != 0u) {
            return float4(baked, select(relight_explicit, source_sample.a, stage_color.a));
        }
        if (relight_explicit) {
            source_sample = float4(baked, select(wp_input.baked_sun_fit.z == 4.0 || composed_lightmap_receiver(wp_input), 1.0, source_sample.a));
        } else {
            
            
            stage_color = float4(material.color.rgb * baked, stage_color.a);
        }
    }
    
    
    var base: float4 = (float4)0;
    if (encoded_modulation_stage() && !relight_vertex_lit) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(base_texel_linear(source_sample), material.color.rgb, encoded_tint) * stage_color;
    }
    if (ninja_snow) { base = ninja_snow_apply_albedo(base, snow); }
    
    
    
    
    let mask_alpha = select((material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u, source_sample.a * material.color.a, base.a);
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha)) {
        discard;
    }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        
        
        if (!opaque_stage) {
            discard;
        }
        var debug_light = float3(0.0);
        if ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u) {
            debug_light = runtime_dynamic_light_debug(wp_input);
        }
        return float4(float3(0.035) + debug_light, base.a);
    }
    let weather = weather_surface_response(wp_input);
    let wetness = weather.wetness;
    let puddle = weather.puddle;
    
    
    var weather_debug_mode = 0u;
    if (ENABLE_WEATHER_SURFACE) {
        weather_debug_mode = uint(max(weather_surface.puddle.w, 0.0) + 0.5);
    }
    if (ENABLE_WEATHER_SURFACE && weather_debug_mode != 0u) {
        return float4(weather_surface_debug(wp_input, weather, weather_debug_mode), 1.0);
    }
    if (ENABLE_WEATHER_SURFACE && wetness > 0.001) {
        base = float4(weather_wet_albedo(base.rgb, weather) * weather_ripple_relief(weather) * weather_water_depth_tint(weather), base.a);
    }
    
    
    let albedo_texel = base_texel_linear(source_sample).rgb;
    let raw_albedo = select(ninja_snow && ninja_snow_composite_mode(), albedo_texel * snow.color_scale, albedo_texel);
    let albedo = select(vertex_baked_pbr, raw_albedo * material.color.rgb, base.rgb);
    let source_map_unbaked_receiver = ENABLE_SOURCE_MAP_WORLD
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && wp_input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    if (ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && wp_input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u) {
        
        
        base = float4(albedo * lighting_settings.map_ambient.rgb, base.a);
    }
    var reflection_lighting = select(encoded_tint, stage_color.rgb * material.color.rgb, stage_color.rgb);
    var shared_pbr = default_pbr_surface(wp_input, albedo, weather);
    if (PBR_SHARED_MATERIAL_EVAL && needs_pbr_surface) {
        shared_pbr = evaluate_pbr_surface(wp_input, albedo, surface_uv, weather, shared_frame);
    }
    if (ninja_snow && ENABLE_PBR) {
        shared_pbr.n = snow.normal;
        shared_pbr.specular_n = weather_reflection_normal(snow.normal, weather);
        shared_pbr.roughness = weather_wet_roughness(snow.roughness, weather);
    }

    
    
    
    
    
    if (irradiance_pbr_path) {
        var indirect_normal = normalize(wp_input.world_normal);
        var diffuse_color = albedo;
        var diffuse_occlusion = 1.0;
        if (ENABLE_PBR) {
            let surface = pbr_surface_for_path(
                wp_input,
                albedo,
                surface_uv,
                weather,
                shared_frame,
                shared_pbr
            );
            indirect_normal = surface.n;
            diffuse_color = diffuse_color * (1.0 - surface.metallic);
            diffuse_occlusion = surface.ao;
        }
        let probe = bevy_irradiance_volume_light(wp_input.world_position, indirect_normal);
        
        
        
        base = float4(probe.irradiance * diffuse_color * diffuse_occlusion, base.a);
    }

    
    
    
    if ((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && wp_input.lightmap_uv.x >= 0.0) {
        let lightmap_sample = wp_sample(lightmap_texture, lightmap_sampler, wp_input.lightmap_uv);
        var lightmap_color = lightmap_sample.rgb;
        if (classic_fullbright) {
            
            
            lightmap_color = float3(1.0);
        } else if (classic_vertex_light) {
            
            
            lightmap_color = select(classic_lightmap_only, float3(1.0), wp_input.color.rgb);
        }
        if (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
            && (material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) == 0u) {
            lightmap_color = light_bsp_surface(lightmap_color, lightmap_sample.a, wp_input);
            if (lighting_settings.baked_sun_debug_mode.x != 0u) {
                return float4(lightmap_color, base.a);
            }
        }
        if (classic_lightmap_only) {
            
            
            base = float4(lightmap_color, base.a);
        } else {
            base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
        reflection_lighting = lightmap_color;
        if (ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u) {
            
            
            let pbr_lightmap = select((pbr_settings.values.w & 2u) != 0u, legacy_rgb_decode(lightmap_color), lightmap_color);
            let baked = static_baked_pbr(wp_input, albedo, surface_uv, pbr_lightmap, weather, shared_frame, shared_pbr);
            base = float4(rend2_baked_color(albedo, pbr_lightmap, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
            reflection_lighting = baked.ibl_radiance;
        }
    }

    if (ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u
        && vertex_baked_pbr && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u) {
        
        let vertex_lighting = select(pbr_settings.values.w != 0u, legacy_rgb_decode(wp_input.color.rgb), wp_input.color.rgb);
        let baked = static_baked_pbr(wp_input, albedo, surface_uv, vertex_lighting, weather, shared_frame, shared_pbr);
        base = float4(rend2_baked_color(albedo, vertex_lighting, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
        reflection_lighting = baked.ibl_radiance;
    }

    
    
    
    if ((material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) != 0u) {
        
        if (ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u) {
            return float4(0.0, 0.0, 0.0, base.a);
        }
        return base;
    }

    
    
    
    if (classic_lightmap_only && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap) {
        base = float4(select(classic_vertex_light, float3(1.0), wp_input.color.rgb), base.a);
    }

    
    
    
    if (ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u && classic_flags == 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
        let static_ao = clamp(wp_input.sky_dir_ao.w, 0.0, 1.0);
        base = float4(base.rgb * static_ao, base.a);
    }
    if (ENABLE_PBR && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u) {
        base = float4(base.rgb + reflection_probe_specular(wp_input, albedo, surface_uv, weather, shared_frame, shared_pbr, reflection_lighting), base.a);
    }
    if ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u) {
        base = float4(base.rgb + voxel_probe_indirect(wp_input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        
        
        if (lighting_settings.runtime_sun_radiance.w < 0.5 && !static_sun_lightmap_receiver(wp_input)) {
        let shadow_rgb = sun_shadow_transmission(wp_input, wp_input.world_normal);
        let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
        let sun_facing = max(dot(normalize(wp_input.world_normal), -light_direction), 0.0);
        let shadow_strength = shadow_settings.params.z * sun_facing;
        base = float4(base.rgb * (float3(1.0) - shadow_strength * (float3(1.0) - shadow_rgb)), base.a);
        }
        
        
        
        
        if (ENABLE_VERTEX_DLIGHTS) {
            base = float4(base.rgb + albedo * wp_input.vertex_dlight, base.a);
        }
        if (ENABLE_LEGACY_DLIGHTS) {
            let projected_lighting = legacy_dynamic_light(wp_input);
            base = float4(base.rgb + albedo * projected_lighting.diffuse_factor, base.a);
        }
        if ((material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
            
        } else if (ENABLE_CLUSTERED_LITE_DLIGHTS) {
            let clustered_lite = clustered_dynamic_light_legacy(wp_input, weather);
            base = float4(base.rgb + albedo * clustered_lite.diffuse_factor + clustered_lite.wet_specular, base.a);
        } else if (ENABLE_PBR && has_pbr_brdf_map) {
            base = float4(base.rgb + clustered_dynamic_light_pbr(wp_input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        } else {
            let legacy_lighting = clustered_dynamic_light_legacy(wp_input, weather);
            base = float4(base.rgb + albedo * legacy_lighting.diffuse_factor + legacy_lighting.wet_specular, base.a);
        }
    } else if (explicit_lightmap_stage && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
        
        
        
        
        
        
        let stage_light = clustered_dynamic_light_legacy(wp_input, weather);
        base = float4(base.rgb + stage_light.diffuse_factor, base.a);
    }
    if (ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && wp_input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u) {
        
        
        
        
        base = float4(max(base.rgb, albedo * lighting_settings.map_minlight.rgb), base.a);
    }
    if (source_map_unbaked_receiver && !ENABLE_MAP_LIGHT_SIMULATION) {
        
        
        
        
        
        base = float4(max(base.rgb, albedo), base.a);
    }
    if (ENABLE_WEATHER_SURFACE && (wetness > 0.001 || puddle > 0.001)) {
        base = float4(base.rgb + weather_surface_coat(wp_input, weather) + weather_sun_glint(wp_input, weather), base.a);
    }
    if (ENABLE_PBR && (material_flags() & MATERIAL_FLAG_EMISSIVE_MAP) != 0u) {
        
        
        
        base = float4(base.rgb + wp_sample(emissive_texture, base_sampler, surface_uv).rgb, base.a);
    }
    if (authored_portal_sampled) {
        
        
        
        let portal_range = max(material.vector_s.w, 0.001);
        let generated_alpha = clamp(distance(wp_input.world_position,
            camera.camera_pos_time.xyz) / portal_range, 0.0, 1.0);
        let portal_alpha = clamp(base.a * generated_alpha, 0.0, 1.0);
        if ((material_flags_w() & MATERIAL_FLAG_PLANAR_SRC_ALPHA) != 0u) {
            
            
            
            base = float4(base.rgb + authored_portal_sample.rgb * portal_alpha, 0.0);
        } else {
            
            base = float4(base.rgb + authored_portal_sample.rgb * (1.0 - portal_alpha), 1.0);
        }
    }
    if (!ENABLE_SURFACE_DEFORMATION) {
        return base;
    }
    return shade_surface_deformation(
        wp_input.world_position,
        wp_input.world_normal,
        material_flags_w(),
        material_tc_gen(),
        wp_input.shell_kind,
        wp_input.shell_coverage,
        base
    );
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_legacy_dlight_pass(VertexOut wp_input, bool _front : SV_IsFrontFace) : SV_Target0 {
    if (wp_input.legacy_dlight_bits == 0u || (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) == 0u || camera.render_flags.x != 0u) {
        discard;
    }

    
    
    
    
    var contribution = openjk_projected_dlight_contribution(wp_input);
    if (dot(contribution, contribution) <= 1.0e-12) {
        discard;
    }

    
    
    
    if (ENABLE_LEGACY_FOG && !(ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        contribution *= 1.0 - legacy_separate_fog(wp_input.world_position).a;
    }
    return float4(contribution, 0.0);
}






#ifndef WP_OVERRIDE_LEGACY_WORLD_ENCODED_BLEND
#define WP_OVERRIDE_LEGACY_WORLD_ENCODED_BLEND (false)
#endif
static const bool LEGACY_WORLD_ENCODED_BLEND = WP_OVERRIDE_LEGACY_WORLD_ENCODED_BLEND;

#ifndef WP_OVERRIDE_JK2_LEGACY_COLOR
#define WP_OVERRIDE_JK2_LEGACY_COLOR (false)
#endif
static const bool JK2_LEGACY_COLOR = WP_OVERRIDE_JK2_LEGACY_COLOR;










float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint) {
    if (encoded_tint) {
        
        
        let tint = floor(clamp(rgb, float3(0.0), float3(1.0)) * 255.0) / 255.0;
        return float4(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}












[shader("fragment")]
[[vk::location(0)]] float4 fs_legacy_srgb_three_stage(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(wp_input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(wp_input.uv, wp_input.lightmap_uv, wp_input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(wp_input.world_position, material_flags_w(),
        wp_input.world_normal, wp_input.shell_kind, wp_input.shell_coverage, wp_input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) {
        discard;
    }
    let shaded_base = shade_surface(wp_input, front);
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) { return shaded_base; }
    let result = apply_jump_shade(classic_three_stage_rgb(wp_input, shaded_base), wp_input.world_position);
    if (ENABLE_LEGACY_FOG) { return encoded_world_output(apply_legacy_fog(result, wp_input.world_position)); }
    return encoded_world_output(result);
}












[shader("vertex")]
AdditiveVertexOut vs_additive_fused2(VertexIn wp_input, uint instance_index : SV_InstanceID) {
    return additive_vertex_output(world_vertex(wp_input, instance_index, 0xffffffffu), 2u);
}
[shader("vertex")]
AdditiveVertexOut vs_additive_fused3(VertexIn wp_input, uint instance_index : SV_InstanceID) {
    return additive_vertex_output(world_vertex(wp_input, instance_index, 0xffffffffu), 3u);
}

[shader("vertex")]
AdditiveVertexOut vs_additive_fused2_legacy(VertexIn wp_input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return additive_vertex_output(world_vertex(wp_input, instance_index, legacy_dlight_surface_id), 2u);
}
[shader("vertex")]
AdditiveVertexOut vs_additive_fused3_legacy(VertexIn wp_input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
    return additive_vertex_output(world_vertex(wp_input, instance_index, legacy_dlight_surface_id), 3u);
}







[shader("fragment")]
[[vk::location(0)]] float4 fs_additive_fused2(AdditiveVertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(wp_input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(wp_input.world_position, material_flags_w(),
        wp_input.world_normal, wp_input.shell_kind, wp_input.shell_coverage, wp_input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(wp_input, 2u);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_additive_fused3(AdditiveVertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(wp_input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(wp_input.world_position, material_flags_w(), wp_input.world_normal, wp_input.shell_kind, wp_input.shell_coverage, wp_input.clip_position.xy, (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(wp_input, 3u);
}


float4 promoted_glass(VertexOut wp_input, bool front) {
    let to_eye = normalize(camera.camera_pos_time.xyz - wp_input.world_position);
    let facing = abs(dot(normalize(wp_input.world_normal), to_eye));
    let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
    return float4(lerp(float3(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
}





float4 hybrid_rendered_mesh_debug(VertexOut wp_input) {
    let delta = wp_input.world_position.y - camera.camera_pos_time.y;
    if (abs(delta) <= 8.0) { return float4(1.0, 0.82, 0.02, 1.0); }
    if (delta > 0.0) { return float4(0.02, 0.92, 0.19, 1.0); }
    return float4(0.98, 0.08, 0.08, 1.0);
}






[shader("fragment")]
[[vk::location(0)]] float4 fs_main(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(wp_input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(wp_input.uv, wp_input.lightmap_uv, wp_input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        wp_input.world_position, material_flags_w(), wp_input.world_normal, wp_input.shell_kind, wp_input.shell_coverage, wp_input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    )) {
        discard;
    }
    
    if (wp_input.ocean_vertex >= 1.0 && ocean.appearance_b.w >= 8.0) {
        return hybrid_rendered_mesh_debug(wp_input);
    }
    
    if ((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u) {
        return promoted_glass(wp_input, front);
    }
    let shaded = shade_surface(wp_input, front);
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_rgb_output(apply_jump_shade(shaded, wp_input.world_position));
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_main_legacy_fog(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(wp_input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(wp_input.uv, wp_input.lightmap_uv, wp_input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        wp_input.world_position, material_flags_w(), wp_input.world_normal, wp_input.shell_kind, wp_input.shell_coverage, wp_input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    )) {
        discard;
    }
    
    if (wp_input.ocean_vertex >= 1.0 && ocean.appearance_b.w >= 8.0) {
        return hybrid_rendered_mesh_debug(wp_input);
    }
    
    if ((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u) {
        return promoted_glass(wp_input, front);
    }
    let shaded = shade_surface(wp_input, front);
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_rgb_output(apply_legacy_fog(apply_jump_shade(shaded, wp_input.world_position), wp_input.world_position));
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_legacy_fog_pass(VertexOut wp_input, bool _front : SV_IsFrontFace) : SV_Target0 {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        discard;
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        wp_input.world_position, material_flags_w(), wp_input.world_normal, wp_input.shell_kind, wp_input.shell_coverage, wp_input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    )) {
        discard;
    }
    let fog = legacy_separate_fog(wp_input.world_position);
    
    if (legacy_fog.values.w >= 1.5) {
        return encoded_world_output(legacy_fog_dither_alpha(fog, wp_input.clip_position.xy));
    }
    return encoded_world_output(fog);
}






















bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_outer(VertexOut wp_input) : SV_Target0 {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    let direction = float3(wp_input.sky_dir_ao.x, -wp_input.sky_dir_ao.z, wp_input.sky_dir_ao.y);
    if (ocean_connected_sky_below_horizon(direction.z)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    if (ENABLE_SKY_DEBUG) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if (probe != 0u) { return sample_sky_cost_probe(direction, probe); }
        if ((camera.render_flags.y & 2u) != 0u) {
            return experimental_star_nest_sky(normalize(direction));
        }
    }
    return sample_outer_sky(direction);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_sky(VertexOut wp_input) : SV_Target0 {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    
    let raw_direction = float3(wp_input.sky_dir_ao.x, -wp_input.sky_dir_ao.z, wp_input.sky_dir_ao.y);
    if (ocean_connected_sky_below_horizon(raw_direction.z)) {
        
        
        if (material_tc_gen() == 4u || (material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u) { discard; }
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    if (ENABLE_SKY_DEBUG) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if (probe != 0u && material_tc_gen() != 4u && (material_flags_w() & MATERIAL_FLAG_SKYBOX) != 0u) {
            return sample_sky_cost_probe(raw_direction, probe);
        }
    }
    let d = normalize(raw_direction);
    
    
    
    if (ENABLE_SKY_DEBUG && (camera.render_flags.y & 2u) != 0u) {
        if (material_tc_gen() == 4u) { discard; }
        return experimental_star_nest_sky(d);
    }
    if (material_tc_gen() == 4u) {
        
        return sky_cloud_color(wp_input, d);
    }
    if ((material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u) {
        
        
        discard;
    }

    return sample_outer_sky(d);
}




@fragment










struct SkyBoxOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float direction_z : TEXCOORD1;
};





SkyBoxOut sky_box_vertex(uint face, uint vertex_index) {
    
    let corners = wp_array_0b58d1317d(
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(1.0, 1.0),
        float2(-1.0, -1.0), float2(1.0, 1.0), float2(-1.0, 1.0),
    );
    let pq = corners[vertex_index];
    var wp_out: SkyBoxOut = (SkyBoxOut)0;
    let direction = sky_box_direction(face, pq.x, pq.y);
    wp_out.clip_position = sky_box_clip(direction);
    wp_out.uv = float2((pq.x + 1.0) * 0.5, (1.0 - pq.y) * 0.5);
    wp_out.direction_z = direction.z;
    return wp_out;
}





struct SkyCloudOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 color : TEXCOORD1;
    [[vk::location(2)]] float direction_z : TEXCOORD2;
};

[shader("vertex")]
SkyCloudOut vs_sky_cloud(uint vertex_index : SV_VertexID, uint face : SV_InstanceID) {
    let corners = wp_array_c244a42c43(
        uint2(0u, 0u), uint2(1u, 0u), uint2(1u, 1u),
        uint2(0u, 0u), uint2(1u, 1u), uint2(0u, 1u),
    );
    let cell = vertex_index / 6u;
    let grid = uint2(cell % 8u, cell / 8u) + corners[vertex_index % 6u];
    let p = float(grid.x) * 0.25 - 1.0;
    let q = float(grid.y) * 0.25 - 1.0;
    let d = sky_box_direction(face, p, q);
    var wp_out: SkyCloudOut = (SkyCloudOut)0;
    wp_out.clip_position = sky_box_clip(d);
    wp_out.uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));
    
    
    wp_out.color = sky_cloud_stage_color(float4(1.0));
    wp_out.direction_z = d.z;
    return wp_out;
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_cloud(SkyCloudOut wp_input) : SV_Target0 {
    if (ocean_connected_sky_below_horizon(wp_input.direction_z)) { discard; }
    let base = wp_sample(base_texture, base_sampler, wp_input.uv) * wp_input.color;
    if (material_alpha_rejects(base.a)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}

[shader("vertex")]
SkyBoxOut vs_sky_box_rt(uint i : SV_VertexID) { return sky_box_vertex(0u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_bk(uint i : SV_VertexID) { return sky_box_vertex(1u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_lf(uint i : SV_VertexID) { return sky_box_vertex(2u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_ft(uint i : SV_VertexID) { return sky_box_vertex(3u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_up(uint i : SV_VertexID) { return sky_box_vertex(4u, i); }
[shader("vertex")]
SkyBoxOut vs_sky_box_dn(uint i : SV_VertexID) { return sky_box_vertex(5u, i); }



float4 sky_box_color(SkyBoxOut wp_input, float4 color) {
    if (ocean_connected_sky_below_horizon(wp_input.direction_z)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    
    
    return outer_sky_identity_light(color);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_box_rt(SkyBoxOut wp_input) : SV_Target0 { return sky_box_color(wp_input, wp_sample(sky_rt, sky_sampler, sky_box_uv(wp_input.uv))); }
[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_box_bk(SkyBoxOut wp_input) : SV_Target0 { return sky_box_color(wp_input, wp_sample(sky_bk, sky_sampler, sky_box_uv(wp_input.uv))); }
[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_box_lf(SkyBoxOut wp_input) : SV_Target0 { return sky_box_color(wp_input, wp_sample(sky_lf, sky_sampler, sky_box_uv(wp_input.uv))); }
[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_box_ft(SkyBoxOut wp_input) : SV_Target0 { return sky_box_color(wp_input, wp_sample(sky_ft, sky_sampler, sky_box_uv(wp_input.uv))); }
[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_box_up(SkyBoxOut wp_input) : SV_Target0 { return sky_box_color(wp_input, wp_sample(sky_up, sky_sampler, sky_box_uv(wp_input.uv))); }
[shader("fragment")]
[[vk::location(0)]] float4 fs_sky_box_dn(SkyBoxOut wp_input) : SV_Target0 { return sky_box_color(wp_input, wp_sample(sky_dn, sky_sampler, sky_box_uv(wp_input.uv))); }






struct OceanFarVertex {
    float4 position : SV_Position;
};

[shader("vertex")]
OceanFarVertex vs_ocean_far(uint i : SV_VertexID) {
    var wp_output: OceanFarVertex = (OceanFarVertex)0;
    
    let corner = float2(float((i << 1u) & 2u), float(i & 2u));
    wp_output.position = float4(corner * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return wp_output;
}

struct OceanFarFragment {
    [[vk::location(0)]] float4 color : SV_Target0;
    float depth : SV_Depth;
};

[shader("fragment")]
OceanFarFragment fs_ocean_far(OceanFarVertex pixel) {
    
    
    let dimensions = float2(wp_dims(ocean_scene));
    let ndc = float2(pixel.position.x / dimensions.x * 2.0 - 1.0,
        1.0 - pixel.position.y / dimensions.y * 2.0);
    
    
    let a = mul(float4(ndc, 0.75, 1.0), ocean_optics.inverse_view_projection);
    let b = mul(float4(ndc, 0.25, 1.0), ocean_optics.inverse_view_projection);
    let ray = normalize(b.xyz / b.w - a.xyz / a.w);
    let eye = camera.camera_pos_time.xyz;
    let sea_height = ocean.spray_planes[0].x; 
    if (abs(ray.y) < 1.0e-7) { discard; }
    let distance_to_plane = (sea_height - eye.y) / ray.y;
    if (distance_to_plane <= 0.0) { discard; }
    let world = eye + ray * distance_to_plane;

    
    
    
    let radius = ocean.appearance_c.w;
    
    
    
    
    let edge_mode = floor(ocean.appearance_a.w);
    var seam_overlap = 0.0;
    if (radius > 0.0 && edge_mode == 1.0) {
        seam_overlap = 0.5 * min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    }
    if (radius <= 0.0 || max(abs(world.x-ocean.clipmap.x),
        abs(world.z-ocean.clipmap.y)) < radius - seam_overlap) { discard; }
    let pool_slot = int(round(ocean.spray_planes[0].z));
    if (!ocean_mask_contains(pool_slot, world.xz)) { discard; }

    let projected = mul(float4(world, 1.0), camera.view_proj);
    
    
    let depth = clamp(projected.z / projected.w, 0.000001, 1.0);

    
    
    var surface: VertexOut = (VertexOut)0;
    surface.clip_position = pixel.position;
    surface.uv = float2(0.0);
    surface.lightmap_uv = float2(0.0);
    surface.color = float4(1.0);
    surface.sky_dir_ao = float4(world-eye, 0.0);
    surface.world_position = world;
    surface.world_normal = float3(0.0, 1.0, 0.0);
    surface.shell_kind = 0u;
    surface.shell_coverage = 0.0;
    surface.ocean_wave_height = 0.0;
    surface.ocean_uv_m = world.xz / max(ocean.ocean_info.z, 0.001);
    surface.ocean_vertex = 2.0 + float(pool_slot);
    surface.pbr_lightgrid_direction = float4(0.0);
    surface.pbr_lightgrid_lighting = float4(0.0);
    surface.vertex_dlight = float3(0.0);
    surface.legacy_dlight_bits = 0u;

    var result: OceanFarFragment = (OceanFarFragment)0;
    
    
    let shaded = shade_surface(surface, eye.y >= sea_height);
    result.color = legacy_rgb_output(apply_jump_shade(shaded, world));
    result.depth = depth;
    return result;
}

func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
func wp_array_c244a42c43(a0: uint2, a1: uint2, a2: uint2, a3: uint2, a4: uint2, a5: uint2) -> uint2[6] { var a: uint2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
