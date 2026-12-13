

PbrMaterialSample sample_pbr_material(float2 uv) {
PbrMaterialSample result = (PbrMaterialSample)0;
    result.roughness = 0.65;
    result.metallic = 0.0;
    result.ao = 1.0;
    result.dielectric_f0 = float3(0.04);
    result.specular_scale = 1.0;

    let packed_rmo = (material_flags() & MATERIAL_FLAG_PACKED_RMO) != 0u;
    if ((packed_rmo && (material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u)) {
        
        
        
        let rmo = companion_sample_roughness(uv);
        result.roughness = rmo.r;
        result.metallic = rmo.g;
        result.ao = rmo.b;
        if (((material_flags() & MATERIAL_FLAG_RMO_SPECULAR_ALPHA) != 0u)) {
            result.specular_scale = rmo.a;
        }
    } else {
        if (((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u)) {
            result.roughness = companion_sample_roughness(uv).r;
        }
        if (((material_flags() & MATERIAL_FLAG_METALLIC_MAP) != 0u)) {
            result.metallic = companion_sample_metallic(uv).r;
        }
    }

    if (((material_flags() & MATERIAL_FLAG_SPECULAR_MAP) != 0u)) {
        let specular = companion_sample_specular(uv);
        result.dielectric_f0 = clamp(specular.rgb, float3(0.0), float3(1.0));
        
        
        if (((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) == 0u)) {
            result.roughness = 1.0 - specular.a;
        }
    }

    if ((material.pbr_params0.z >= 0.0)) {
        result.roughness = material.pbr_params0.z;
    }
    if ((material.pbr_params1.w > 0.5)) {
        result.dielectric_f0 = clamp(material.pbr_params1.xyz, float3(0.0), float3(1.0));
    }

    
    
    result.roughness = clamp(result.roughness, 0.02, 1.0);
    result.metallic = clamp(result.metallic, 0.0, 1.0);
    result.ao = clamp(result.ao, 0.0, 1.0);
    return result;
}
