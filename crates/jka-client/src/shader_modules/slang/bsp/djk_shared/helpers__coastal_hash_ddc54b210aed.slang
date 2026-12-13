

uint coastal_hash(int2 coordinate) {
return (uint(coordinate.x)*73856093u)^(uint(coordinate.y)*19349663u);
}


uint coastal_cell(int2 coordinate) {
let tile=int2(floor(float2(coordinate)/16.0));
    let local=coordinate-tile*16;
    var index=coastal_hash(tile)&coastal_params.control.y;
    for (var probe=0u;probe<=coastal_params.control.y;probe++) {
        let record=coastal_lookup[index];
        if ((record.w==0)) {return 0xffffffffu;}
        if ((all(record.xy==tile))) {
            let address=uint(record.z+local.y*16+local.x);
            if ((coastal_params.control.w!=0u)) {return asuint(coastal_lookup[address/4u][address%4u]);}
            return address;
        }
        index=(index+1u)&coastal_params.control.y;
    }
    return 0xffffffffu;
}


bool coastal_open_at(int2 coordinate, uint axis) {
let k=coastal_cell(coordinate);if ((k==0xffffffffu)) {return false;}
    return (uint(djk_coastal_record(k).accounting.w)&(1u<<axis))!=0u;
}


bool coastal_connected(int2 a, int2 b) {
let delta=b-a;if ((all(delta==int2(0)))) {return true;}
    let x=djk_select(0u,1u,delta.x>0);let y=djk_select(2u,3u,delta.y>0);
    if ((delta.x==0)) {return coastal_open_at(a,y);}
    if ((delta.y==0)) {return coastal_open_at(a,x);}
    return (coastal_open_at(a,x)&&coastal_open_at(int2(b.x,a.y),y))
        ||(coastal_open_at(a,y)&&coastal_open_at(int2(a.x,b.y),x));
}


bool ocean_sky_exterior(float2 position) {
return ocean.authored_plane.w > 1.5
        && (any(position < ocean.authored_bounds.xy)
            || any(position > ocean.authored_bounds.zw));
}


CoastalSample sample_coastal(float3 position) {
CoastalSample result = (CoastalSample)0;
    result.field=float4(0.0);result.slope=float2(0.0);
    
    if ((ocean_sky_exterior(position.xz) || coastal_params.control.x==0u
        || coastal_surface.Load(0)!=0u || ocean.authored_plane.w<0.5
        || abs(ocean.spray_planes[0].z-coastal_params.grid.w)>0.1
        || abs(position.y-coastal_params.grid.z)>0.5)) {return result;}
    let cell=position.xz*float2(1.0,-1.0)/coastal_params.grid.x-float2(0.5);
    let base=int2(floor(cell));let blend=frac(cell);
    let anchor=int2(floor(cell+float2(0.5)));
    let alpha=coastal_params.limits.x;
    var total=0.0;var retained=0.0;
    for (var corner=0u;corner<4u;corner++) {
        let offset=int2(int(corner&1u),int(corner>>1u));
        if ((!coastal_connected(anchor,base+offset))) {continue;}
        let k=coastal_cell(base+offset);if ((k==0xffffffffu)) {continue;}
        let record=djk_coastal_record(k);
        let djk_sample=lerp(record.previous,record.current,alpha);
        let geometric_weight=djk_select(1.0-blend.x,blend.x,offset.x==1)*djk_select(1.0-blend.y,blend.y,offset.y==1);
        retained+=geometric_weight;
        let w=geometric_weight*djk_sample.w;
        result.field=float4(result.field.xyz+djk_sample.xyz*w,result.field.w);
        result.slope+=lerp(record.slopes.xy,record.slopes.zw,alpha)*w;
        total+=w;
    }
    if ((total>0.00001)) {result.field=float4(result.field.xyz/total,result.field.w);result.slope/=total;}
    result.field.w=total/max(retained,0.00001);
    return result;
}


float4 sample_ocean_interaction(float3 position) {
if ((ocean_interaction.domains[0].controls.w < 0.5)) { return float4(0.0); }
    let body_bounds = djk_select(ocean.authored_bounds, ocean.spray_bounds[0], ocean.authored_plane.w > 0.5);
    let body_id = djk_select(0.0, ocean.spray_planes[0].z+1.0, ocean.authored_plane.w > 0.5);
    for (var i = 0u; i < 4u; i++) {
        let domain = ocean_interaction.domains[i];
        if ((domain.controls.x < 0.5 || abs(domain.identity.x-body_id) > 0.1 || abs(domain.region.w-position.y) > 0.5
            || any(abs(domain.bounds-body_bounds) > float4(0.1)))) { continue; }
        let uv = (position.xz-domain.region.xy)*domain.region.z;
        if ((any(uv < float2(0.0)) || any(uv > float2(1.0)))) { return float4(0.0); }
        let field = textureSampleLevel(ocean_interaction_field, ocean_sampler, uv, int(i), 0.0);
        return float4(field.xyz*domain.controls.z, domain.controls.y);
    }
    return float4(0.0);
}
