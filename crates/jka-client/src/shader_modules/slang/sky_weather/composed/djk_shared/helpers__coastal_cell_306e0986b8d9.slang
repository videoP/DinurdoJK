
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
    return (uint(djk_coastal_cell(k).accounting.w)&(1u<<axis))!=0u;
}

bool coastal_connected(int2 a, int2 b) {
    let delta=b-a;if (all(delta==int2(0))) {return true;}
    let x=select(delta.x>0, 1u, 0u);let y=select(delta.y>0, 3u, 2u);
    if (delta.x==0) {return coastal_open_at(a,y);}
    if (delta.y==0) {return coastal_open_at(a,x);}
    return (coastal_open_at(a,x)&&coastal_open_at(int2(b.x,a.y),y))
        ||(coastal_open_at(a,y)&&coastal_open_at(int2(a.x,b.y),x));
}

CoastalSample sample_coastal(float3 position) {
    CoastalSample result = {};
    result.field=float4(0.0);result.slope=float2(0.0);

    if (ocean_sky_exterior(position.xz) || coastal_params.control.x==0u
        || coastal_surface.Load(0u)!=0u || ocean.authored_plane.w<0.5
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
        let record=djk_coastal_cell(k);
        let djk_sample=lerp(record.previous,record.current,alpha);
        let geometric_weight=select(offset.x==1, blend.x, 1.0-blend.x)*select(offset.y==1, blend.y, 1.0-blend.y);
        retained+=geometric_weight;
        let w=geometric_weight*djk_sample.w;
        result.field=float4(result.field.xyz+djk_sample.xyz*w,result.field.w);
        result.slope+=lerp(record.slopes.xy,record.slopes.zw,alpha)*w;
        total+=w;
    }
    if (total>0.00001) {result.field=float4(result.field.xyz/total,result.field.w);result.slope/=total;}
    result.field.w=total/max(retained,0.00001);
    return result;
}

struct OceanInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};

struct OceanInteractionDomains {
    OceanInteractionDomain domains[4];
};

[[vk::binding(7, 6)]] ConstantBuffer<OceanInteractionDomains> ocean_interaction;
