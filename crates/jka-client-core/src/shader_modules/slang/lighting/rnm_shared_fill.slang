// Static surfel reconstruction into the four RNM layers
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint2 textureDimensions(RWTexture2DArray<float4> tex) { uint w, h, d; tex.GetDimensions(w, h, d); return uint2(w, h); }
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
void textureStore(RWTexture2DArray<float4> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v; }
void textureStore(RWTexture2DArray<float> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint4> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v; }

struct BakeParams {
    uint4 counts;
    uint4 page;
    float4 settings;
    uint4 packed;
    uint4 borders;
};

struct BakeTexel {
    float4 position;
    float4 normal;
};

struct BakeWorkRanges {
    uint4 ranges[1024];
};

struct BakeLayers {
    float3 l[4];
};

static const uint NONE = 0xffffffffu;

[[vk::binding(0, 1)]] ConstantBuffer<BakeParams> bake : register(b0, space1);

[[vk::binding(1, 1)]] StructuredBuffer<BakeTexel> bake_texels : register(t1, space1);

uint djk_length_bake_texels() { uint n, stride; bake_texels.GetDimensions(n,stride); return n; }

[[vk::binding(2, 1)]] RWStructuredBuffer<float4> bake_accum : register(u2, space1);

uint djk_length_bake_accum() { uint n, stride; bake_accum.GetDimensions(n,stride); return n; }

[[vk::binding(4, 1)]] StructuredBuffer<uint> bake_texel_index : register(t4, space1);

uint djk_length_bake_texel_index() { uint n, stride; bake_texel_index.GetDimensions(n,stride); return n; }

[[vk::binding(6, 1)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> bake_output : register(u6, space1);

[[vk::binding(7, 1)]] StructuredBuffer<uint4> bake_dilate : register(t7, space1);

uint djk_length_bake_dilate() { uint n, stride; bake_dilate.GetDimensions(n,stride); return n; }

[[vk::binding(18, 1)]] ConstantBuffer<BakeWorkRanges> bake_work : register(b18, space1);

static const int BAKE_FILTER_RADIUS = 3;

[[vk::binding(17, 1)]] StructuredBuffer<uint4> shared_blends : register(t17, space1);

uint djk_length_shared_blends() { uint n, stride; shared_blends.GetDimensions(n,stride); return n; }

uint2 bake_work_range(uint k);

uint bake_work_index(uint w);

float3 bake_irradiance(uint i, uint layer);

bool bake_valid(uint i);

uint bake_adjacent(uint i, int2 d);

uint bake_reach(uint i, int2 offset, bool through_invalid);

float bake_variance(uint i);

float bake_trust(uint i);

BakeLayers bake_resolved(uint i);

void bake_store(uint page, uint2 xy, BakeLayers layers);

void bake_fill_shared_receiver(uint index);


uint2 bake_work_range(uint k) {
let v = bake_work.ranges[k / 2u];
    return djk_select(v.xy, v.zw, (k & 1u) != 0u);
}


uint bake_work_index(uint w) {
var lo = 0u;
    var hi = bake.counts.y;
    for (var step = 0u; step < 12u; step++) {
        if ((lo >= hi)) { break; }
        let mid = (lo + hi) / 2u;
        if ((bake_work_range(mid).y <= w)) { lo = mid + 1u; } else { hi = mid; }
    }
    let begin = djk_select(0u, bake_work_range(max(lo, 1u) - 1u).y, lo > 0u);
    return bake_work_range(lo).x + (w - begin);
}


float3 bake_irradiance(uint i, uint layer) {
let count = bake_accum[i * 4u].w;
    if ((count <= 0.0)) { return float3(0.0); }
    return bake_accum[i * 4u + layer].rgb * (6.283185307179586 / count);
}


bool bake_valid(uint i) {
let count = bake_accum[i * 4u].w;
    return count > 0.0 && bake_accum[i * 4u + 1u].w <= 0.1 * count;
}


uint bake_adjacent(uint i, int2 d) {
if ((all(d == int2(0)))) { return i; }
    let at = asuint(bake_texels[i].position.w);
    if ((((at >> 8u) & (1u << uint((d.y + 1) * 3 + d.x + 1))) == 0u)) { return NONE; }
    let packed = asuint(bake_texels[i].normal.w);
    let p = int2(int(packed & 0xffffu), int(packed >> 16u)) + d;
    if ((any(p < int2(0)) || any(p >= int2(bake.page.xy)))) { return NONE; }
    let j = bake_texel_index[((at & 0xffu) * bake.page.y + uint(p.y)) * bake.page.x + uint(p.x)];
    
    if ((j == NONE || asuint(bake_texels[j].normal.w) != (uint(p.x) | (uint(p.y) << 16u)))) { return NONE; }
    return j;
}


uint bake_reach(uint i, int2 offset, bool through_invalid) {
let steps = max(abs(offset.x), abs(offset.y));
    var at = i;
    var done = int2(0);
    for (var s = 1; s <= steps; s++) {
        let next = int2(round(float2(offset) * (float(s) / float(steps))));
        at = bake_adjacent(at, next - done);
        if ((at == NONE)) { return NONE; }
        if ((!through_invalid && !bake_valid(at))) { return NONE; }
        done = next;
    }
    return at;
}


float bake_variance(uint i) {
let count = bake_accum[i * 4u].w;
    if ((count <= 1.0)) { return 0.0; }
    let mean = bake_accum[i * 4u].rgb / count;
    return max(bake_accum[i * 4u + 2u].w / count - dot(mean, mean), 0.0) * (39.47841760435743 / count);
}


float bake_trust(uint i) {
let peak = bake_accum[i * 4u + 3u].w;
    let total = dot(bake_accum[i * 4u].rgb, float3(1.0));
    let trust = clamp(0.1 * total / max(peak, 1e-20), 1e-3, 1.0);
    return trust;
}


BakeLayers bake_resolved(uint i) {
BakeLayers djk_out = (BakeLayers)0;
    let valid = bake_valid(i);
    let normal = bake_texels[i].normal.xyz;
    let centre = bake_irradiance(i, 0u);
    var variance = 0.0;
    if ((valid)) {
        var weight = 0.0;
        for (var dy = -1; dy <= 1; dy++) { for (var dx = -1; dx <= 1; dx++) {
            let j = bake_adjacent(i, int2(dx, dy));
            if ((j == NONE || !bake_valid(j))) { continue; }
            let w = float((2 - abs(dx)) * (2 - abs(dy)));
            variance += w * bake_variance(j);
            weight += w;
        }}
        variance /= weight;
    }
    var sum = 0.0;
    for (var dy = -BAKE_FILTER_RADIUS; dy <= BAKE_FILTER_RADIUS; dy++) {
        for (var dx = -BAKE_FILTER_RADIUS; dx <= BAKE_FILTER_RADIUS; dx++) {
            let j = bake_reach(i, int2(dx, dy), !valid);
            if ((j == NONE || !bake_valid(j))) { continue; }
            
            let facing = max(dot(normal, bake_texels[j].normal.xyz), 0.0);
            var w = exp(-float(dx * dx + dy * dy) / 4.5) * pow(facing, 16.0) * bake_trust(j);
            if ((valid)) {
                let delta = bake_irradiance(j, 0u) - centre;
                w *= exp(-dot(delta, delta) / (8.0 * (variance + bake_variance(j)) + 1e-12));
            }
            for (var k = 0u; k < 4u; k++) { djk_out.l[k] += w * bake_irradiance(j, k); }
            sum += w;
        }
    }
    if ((sum > 0.0)) {
        for (var k = 0u; k < 4u; k++) { djk_out.l[k] /= sum; }
    } else {
        for (var k = 0u; k < 4u; k++) { djk_out.l[k] = bake_irradiance(i, k); }
    }
    return djk_out;
}


void bake_store(uint page, uint2 xy, BakeLayers layers) {
for (var layer = 0u; layer < 4u; layer++) {
        let slot=page*4u+layer;
        let value=float4(min(layers.l[layer],float3(65504.0)),1.0);
        let tile=uint2(slot%bake.packed.x,slot/bake.packed.x)*bake.packed.yz;
        textureStore(bake_output,int2(tile+xy),0,value);
    }
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_fill_shared(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w=id.x+id.y*nwg.x*64u;
    if ((w>=bake.borders.y)) {return;}
    bake_fill_shared_receiver(bake.borders.x+w);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_fill_shared_packed(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w=id.x+id.y*nwg.x*64u;
    if ((w>=bake.borders.y)) {return;}
    bake_fill_shared_receiver(bake_work_index(w));
}


void bake_fill_shared_receiver(uint index) {
let d=bake_dilate[index];
    let xy=uint2(d.y&65535u,d.y>>16u);
    BakeLayers layers = (BakeLayers)0;
    var sum=0.0;
    if ((d.w!=0u)) {
        let anchors=shared_blends[d.w-1u];
        for (var j=0u;j<4u;j++) {
            let i=anchors[j];
            if ((i==NONE)) {continue;}
            if ((!bake_valid(i))) {continue;}
            let at=asuint(bake_texels[i].normal.w);
            let delta=float2(xy)-float2(float(at&65535u),float(at>>16u));
            let weight=1.0/max(dot(delta,delta),0.25);
            let anchor=bake_resolved(i);
            for (var k=0u;k<4u;k++) {layers.l[k]+=weight*anchor.l[k];}
            sum+=weight;
        }
    }
    if ((sum>0.0)) {for (var k=0u;k<4u;k++) {layers.l[k]/=sum;}}
    else {layers=bake_resolved(d.z);}
    bake_store(d.x,xy,layers);
}
