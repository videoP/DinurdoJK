// Two levels: one word per 8x8 block of lightmap texels (0: no tile in it),
// then the block's own 64 entries. adaptive_sun.rs combine_detail writes both.
uint adaptive_tile_entry(uint table,uint2 cell,uint columns,uint width) {
    uint block=adaptive_sun_word(table+(cell.y>>3u)*((columns+7u)>>3u)+(cell.x>>3u),width);
    if (block==0u) return 0u;
    return adaptive_sun_word(block+(cell.y&7u)*8u+(cell.x&7u),width);
}
// Hardware-filtered virtual tiles; all interpolation knots resolved at bake.
float2 adaptive_sun_lookup_impl(float2 uv,bool diagnostic) {
    uint width,height,levels;
    static_sun_detail.GetDimensions(0u,width,height,levels);
    if (width!=4096u || height<2u) return float2(0.0);
    uint lw,lh,ll;
    lightmap_texture.GetDimensions(0u,lw,lh,ll);
    uint2 dims=uint2(lw,lh);
    float2 at=clamp(uv*float2(dims*8u)-0.5,float2(0.0),float2(dims*8u-1u));
    uint2 cell=uint2(at)/8u;
    uint entry=adaptive_tile_entry(16u,cell,dims.x,width);
    if (entry==0u) return float2(0.0);
    float2 local=at-float2(cell*8u);
    if (diagnostic) {
        uint mask=(entry>>26u)&15u;
        float2 f=clamp(local-7.0,float2(0.0),float2(1.0));
        float a=float(mask&1u),b=float((mask>>1u)&1u),c=float((mask>>2u)&1u),d=float((mask>>3u)&1u);
        return float2(0.0,lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y));
    }
    float2 origin=float2(float(entry&4095u),float(((entry>>12u)&4095u)+adaptive_sun_word(0u,width)));
    float2 tile_uv=(origin+float2(1.5)+local*(float(1u<<(entry>>30u))*0.5))/float2(width,height);
    float4 channels=static_sun_detail.SampleLevel(lightmap_sampler,tile_uv,0.0);
    float delta=(channels[(entry>>24u)&3u]*255.0-128.0)/127.0;
    return float2(delta,0.0);
}
float2 adaptive_sun_lookup(float2 uv) {return adaptive_sun_lookup_impl(uv,true);}
float adaptive_sun_delta(float2 uv) {return adaptive_sun_lookup_impl(uv,false).x;}

float3 adaptive_local_delta(float2 uv) {
    uint width,height,levels;
    static_sun_detail.GetDimensions(0u,width,height,levels);
    if (width!=4096u || height<2u) return float3(0.0);
    uint base=adaptive_sun_word(3u,width);
    if (base==0u) return float3(0.0);
    uint lw,lh,ll;
    lightmap_texture.GetDimensions(0u,lw,lh,ll);
    uint2 dims=uint2(lw,lh);
    float2 at=clamp(uv*float2(dims*8u)-0.5,float2(0.0),float2(dims*8u-1u));
    uint2 cell=uint2(at)/8u;
    uint entry=adaptive_tile_entry(base,cell,dims.x,width);
    if (entry==0u) return float3(0.0);
    float2 local=at-float2(cell*8u);
    float2 origin=float2(float(entry&4095u),float(((entry>>12u)&4095u)+adaptive_sun_word(7u,width)));
    float2 tile_uv=(origin+float2(1.5)+local*(float(1u<<(entry>>30u))*0.5))/float2(width,height);
    float3 scale=float3(asfloat(adaptive_sun_word(4u,width)),asfloat(adaptive_sun_word(5u,width)),asfloat(adaptive_sun_word(6u,width)));
    return (static_sun_detail.SampleLevel(lightmap_sampler,tile_uv,0.0).rgb*255.0-128.0)/127.0*scale;
}

// The page with its lamps' fine tiles. Those hold ungraded light, so under the map grade
// (bit 3) they take the compositor's slope: the page's alpha in Live, sun_aux.a in Baked.
float3 refine_composed_lamps(float3 lightmap,float alpha,float2 uv) {
    float3 delta=adaptive_local_delta(uv);
    if (all(delta==float3(0.0))) return lightmap;
    if ((lighting_settings.baked_sun_debug_mode.w & (1u<<3u))!=0u) {
        float slope=alpha;
        if ((lighting_settings.baked_sun_debug_mode.w & (1u<<9u))==0u) {
            float packed=static_sun_aux.SampleLevel(lightmap_sampler,uv,0.0).a;
            slope=packed/max(1.0-packed,0.001);
        }
        delta*=slope;
    }
    return max(lightmap+delta,float3(0.0));
}

float4 refine_composed_sun(float3 lightmap,float flux,VertexOut input) {
    if ((lighting_settings.baked_sun_debug_mode.w & (1u<<10u))==0u || (!ENABLE_RUNTIME_CELESTIAL || lighting_settings.runtime_sun_radiance.w < 0.5)) return float4(lightmap,flux);
    float delta=adaptive_sun_delta(input.lightmap_uv);
    if (delta==0.0) return float4(lightmap,flux);
    float3 gain=float3(1.0);
    if ((lighting_settings.baked_sun_debug_mode.w & (1u<<8u))!=0u) gain=baked_sky_overlay_gain(input.lightmap_uv);
    float gain_y=max(baked_luminance(gain),1e-4);
    float corrected=max(flux+delta*gain_y,0.0);
    float applied=(corrected-flux)/gain_y;
    return float4(max(lightmap+lighting_settings.runtime_sun_radiance.rgb*gain*applied,float3(0.0)),corrected);
}
