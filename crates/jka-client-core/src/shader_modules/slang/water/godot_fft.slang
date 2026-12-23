// WP04 source candidate. Reference: crates/jka-client-core/src/ocean_compute.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
static const float PI = 3.141592653589793;
static const float G = 9.81;
static const uint MAX_MAP_SIZE = 1024u;
static const uint NUM_SPECTRA = 4u;
static const uint NUM_CASCADES = 3u;

struct CascadeParams {
    float4 tile;
    float4 spectrum;
    float4 shape;
    float4 foam;
    uint4 seed;
    float4 time;
};

struct OceanState {
    uint4 values;
};

[[vk::binding(0, 0)]] StructuredBuffer<CascadeParams> cascade_params : register(t0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> spectrum_data : register(u1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> butterfly_data : register(u2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<float2> fft_data : register(u3, space0);
[[vk::binding(4, 0)]] RWStructuredBuffer<float> foam_data : register(u4, space0);
[[vk::binding(5, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> displacement_map : register(u5, space0);
[[vk::binding(6, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> normal_map : register(u6, space0);
[[vk::binding(7, 0)]] ConstantBuffer<OceanState> state : register(b7, space0);

uint map_size() { return state.values.y; }
uint active_cascade() { return state.values.x; }
float2 complex_mul(float2 a, float2 b) {
    return float2(a.x*b.x - a.y*b.y, a.x*b.y + a.y*b.x);
}
float2 complex_conj(float2 a) { return float2(a.x, -a.y); }
float2 complex_exp(float x) { return float2(cos(x), sin(x)); }

float2 hash2(uint2 x) {
    var h32 = x.y + 374761393u + x.x*3266489917u;
    h32 = 2246822519u * (h32 ^ (h32 >> 15u));
    h32 = 3266489917u * (h32 ^ (h32 >> 13u));
    let n = h32 ^ (h32 >> 16u);
    let rz = uint2(n, n*48271u);
    return float2((rz >> uint2(1u)) & uint2(0x7fffffffu)) / float(0x7fffffffu);
}
float2 gaussian(float2 x) {
    let safe_x = max(x.x, 1e-7);
    let r = sqrt(-2.0 * log(safe_x));
    let theta = 2.0*PI*x.y;
    return float2(r*cos(theta), r*sin(theta));
}
float2 dispersion(float k, float depth) {
    let a = k*depth;
    let b = tanh(a);
    let w = sqrt(G*k*b);
    let dw = 0.5*G*(b + a*(1.0-b*b))/max(w, 1e-7);
    return float2(w, dw);
}
float lh_norm(float s) {
    let a = sqrt(max(s, 1e-7));
    if (s < 0.4) {
        return (0.5/PI) + s*(0.220636+s*(-0.109+s*0.090));
    }
    return rsqrt(PI)*(a*0.5 + (1.0/a)*0.0625);
}
float lh_function(float s, float theta) {
    return lh_norm(s) * pow(abs(cos(theta*0.5)), 2.0*s);
}
float directional_spread(float w, float wp, float wind_speed, float theta, float angle, float swell) {
    let p = w/wp;
    var s: float;
    if (w <= wp) {
        s = 6.97*pow(abs(p), 4.06);
    } else {
        s = 9.77*pow(abs(p), -2.33 - 1.45*(wind_speed*wp/G - 1.17));
    }
    let s_xi = 16.0*tanh(wp/w)*swell*swell;
    return lh_function(s+s_xi, theta-angle);
}
float tma_spectrum(float w, float wp, float alpha, float depth) {
    let beta = 1.25;
    let gamma = 3.3;
    var sigma = 0.09;
    if (w <= wp) { sigma = 0.07; }
    let r = exp(-(w-wp)*(w-wp)/(2.0*sigma*sigma*wp*wp));
    let jonswap = (alpha*G*G)/pow(w,5.0) * exp(-beta*pow(wp/w,4.0)) * pow(gamma,r);
    let wh = min(w*sqrt(depth/G),2.0);
    var attenuation = 1.0 - 0.5*(2.0-wh)*(2.0-wh);
    if (wh <= 1.0) { attenuation = 0.5*wh*wh; }
    return jonswap*attenuation;
}
uint spectrum_index(uint cascade, uint x, uint y) {
    let n = map_size();
    return cascade*n*n + y*n + x;
}
float2 get_spectrum_amplitude(uint cascade, uint2 id) {
    let p = cascade_params[cascade];
    let n = map_size();
    let tile = p.tile.xy;
    let dk = float2(2.0*PI)/tile;
    let centered = float2(id) - float2(float(n)*0.5);
    if (all(centered == float2(0.0)) || any(abs(centered) >= float2(256.0))) { return float2(0.0); }
    let k_vec = centered*dk;
    let k = length(k_vec);
    let theta = atan2(k_vec.x, k_vec.y);
    let disp = dispersion(k,p.shape.x);
    let w = disp.x;
    let w_norm = disp.y/k*dk.x*dk.y;
    let s = tma_spectrum(w,p.spectrum.y,p.spectrum.x,p.shape.x);
    let directed = directional_spread(w,p.spectrum.y,p.spectrum.z,theta,p.spectrum.w,p.shape.y);
    let d = lerp(0.5/PI,directed,1.0-p.shape.w) * exp(-(1.0-p.shape.z)*(1.0-p.shape.z)*k*k);
    let parent_id = uint2(int2(centered) + int2(256));
    return gaussian(hash2(parent_id+p.seed.xy))*sqrt(max(0.0,2.0*s*d*w_norm));
}

[shader("compute")]
[numthreads(16, 16, 1)]
void spectrum_compute(uint3 gid : SV_DispatchThreadID) {
    let n = map_size();
    if (gid.x >= n || gid.y >= n || gid.z >= NUM_CASCADES) { return; }
    let id0 = gid.xy;
    let id1 = uint2((n-id0.x)%n,(n-id0.y)%n);
    let a = get_spectrum_amplitude(gid.z,id0);
    let b = complex_conj(get_spectrum_amplitude(gid.z,id1));
    spectrum_data[spectrum_index(gid.z,gid.x,gid.y)] = float4(a,b);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void fft_butterfly(uint3 gid : SV_DispatchThreadID) {
    let n = map_size();
    let col = gid.x;
    let stage = gid.y;
    if (col >= n/2u || stage >= uint(firstbithigh(n))) { return; }
    let stride = 1u << stage;
    let mid = n >> (stage+1u);
    let i = col >> stage;
    let j = col & (stride-1u);
    let twiddle = complex_exp(PI/float(stride)*float(j));
    let r0 = stride*(i+0u)+j;
    let r1 = stride*(i+mid)+j;
    let w0 = stride*(2u*i+0u)+j;
    let w1 = stride*(2u*i+1u)+j;
    let read_indices = float2(asfloat(r0),asfloat(r1));
    butterfly_data[stage*n+w0] = float4(read_indices,twiddle);
    butterfly_data[stage*n+w1] = float4(read_indices,-twiddle);
}

uint fft_index(uint _cascade, uint ping, uint spectrum, uint x, uint y) {

    let n = map_size();
    return ping*NUM_SPECTRA*n*n + spectrum*n*n + y*n+x;
}

[shader("compute")]
[numthreads(16, 16, 1)]
void spectrum_modulate(uint3 gid : SV_DispatchThreadID) {
    let n = map_size();
    if (gid.x >= n || gid.y >= n) { return; }
    let c = active_cascade();
    let p = cascade_params[c];
    let centered = float2(gid.xy)-float2(float(n)*0.5);
    let k_vec = centered*float2(2.0*PI)/p.tile.xy;
    let k = length(k_vec)+1e-6;
    let k_unit = k_vec/k;
    let h0 = spectrum_data[spectrum_index(c,gid.x,gid.y)];
    let phase = sqrt(G*k*tanh(k*p.shape.x))*p.time.x;
    let modulation = complex_exp(phase);
    let h = complex_mul(h0.xy,modulation)+complex_mul(h0.zw,complex_conj(modulation));
    let h_inv = float2(-h.y,h.x);
    let hx = h_inv*k_unit.y;
    let hy = h;
    let hz = h_inv*k_unit.x;
    let dhy_dx = h_inv*k_vec.y;
    let dhy_dz = h_inv*k_vec.x;
    let dhx_dx = -h*k_vec.y*k_unit.y;
    let dhz_dz = -h*k_vec.x*k_unit.x;
    let dhz_dx = -h*k_vec.y*k_unit.x;
    fft_data[fft_index(c,0u,0u,gid.x,gid.y)] = float2(hx.x-hy.y,hx.y+hy.x);
    fft_data[fft_index(c,0u,1u,gid.x,gid.y)] = float2(hz.x-dhy_dx.y,hz.y+dhy_dx.x);
    fft_data[fft_index(c,0u,2u,gid.x,gid.y)] = float2(dhy_dz.x-dhx_dx.y,dhy_dz.y+dhx_dx.x);
    fft_data[fft_index(c,0u,3u,gid.x,gid.y)] = float2(dhz_dz.x-dhz_dx.y,dhz_dz.y+dhz_dx.x);
}

// 1024 lanes, ping-pong halves; every lane must reach every barrier.
groupshared float2 row_shared[2048];
[shader("compute")]
[numthreads(1024, 1, 1)]
void fft_compute(uint3 gid : SV_DispatchThreadID, uint3 lid : SV_GroupThreadID) {
    let n = map_size();
    let col = lid.x;
    let row = gid.y;
    let spec = gid.z;
    let lane_valid = col < n && row < n && spec < NUM_SPECTRA;
    let c = active_cascade();
    if (lane_valid) {
        row_shared[col] = fft_data[fft_index(c,0u,spec,col,row)];
    } else {
        row_shared[col] = float2(0.0);
    }
    let stages = uint(firstbithigh(n));
    for (var stage=0u; stage<stages; stage=stage+1u) {
        GroupMemoryBarrierWithGroupSync();
        if (lane_valid) {
            let read_ping = stage & 1u;
            let write_ping = (stage+1u)&1u;
            let b = butterfly_data[stage*n+col];
            let reads = uint2(asuint(b.x),asuint(b.y));
            let upper = row_shared[read_ping*MAX_MAP_SIZE+reads.x];
            let lower = row_shared[read_ping*MAX_MAP_SIZE+reads.y];
            row_shared[write_ping*MAX_MAP_SIZE+col] = upper+complex_mul(lower,b.zw);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane_valid) {
        fft_data[fft_index(c,1u,spec,col,row)] = row_shared[(stages&1u)*MAX_MAP_SIZE+col];
    }
}

// 33-wide padded tile. Edge invocations contribute zeros and still synchronize.
groupshared float2 transpose_tile[1056];
[shader("compute")]
[numthreads(32, 32, 1)]
void transpose(uint3 wid : SV_GroupID, uint3 lid : SV_GroupThreadID, uint3 gid : SV_DispatchThreadID) {
    let n = map_size();
    let spec = gid.z;
    let input_valid = gid.x < n && gid.y < n && spec < NUM_SPECTRA;
    let c = active_cascade();
    let local_index = lid.y*33u+lid.x;

    if (input_valid) {
        transpose_tile[local_index] = fft_data[fft_index(c,1u,spec,gid.x,gid.y)];
    } else {
        transpose_tile[local_index] = float2(0.0);
    }
    GroupMemoryBarrierWithGroupSync();

    let out_x = wid.y*32u+lid.x;
    let out_y = wid.x*32u+lid.y;
    if (out_x < n && out_y < n && spec < NUM_SPECTRA) {
        fft_data[fft_index(c,0u,spec,out_x,out_y)] = transpose_tile[lid.x*33u+lid.y];
    }
}

[shader("compute")]
[numthreads(16, 16, 2)]
void fft_unpack(uint3 gid : SV_DispatchThreadID, uint3 lid : SV_GroupThreadID) {
    let n = map_size();
    if (gid.x>=n || gid.y>=n) { return; }
    let c = active_cascade();
    let sign_shift = ((((gid.x&1u)^(gid.y&1u)) != 0u) ? (-1.0) : (1.0));
    let a = fft_data[fft_index(c,1u,lid.z*2u,gid.x,gid.y)];
    let b = fft_data[fft_index(c,1u,lid.z*2u+1u,gid.x,gid.y)];
    if (lid.z==0u) {
        displacement_map[int3(int2(gid.xy), int(c))] = float4(a.x,a.y,b.x,0.0)*sign_shift;
    } else {
        let p = cascade_params[c];
        let s1 = fft_data[fft_index(c,1u,1u,gid.x,gid.y)];
        let s2 = fft_data[fft_index(c,1u,2u,gid.x,gid.y)];
        let s3 = fft_data[fft_index(c,1u,3u,gid.x,gid.y)];
        let dhy_dx = s1.y*sign_shift;
        let dhy_dz = s2.x*sign_shift;
        let dhx_dx = s2.y*sign_shift*p.tile.z;
        let dhz_dz = s3.x*sign_shift*p.tile.z;
        let dhz_dx = s3.y*sign_shift*p.tile.z;
        let jacobian = (1.0+dhx_dx)*(1.0+dhz_dz)-dhz_dx*dhz_dx;
        let foam_factor = -min(0.0,jacobian-p.foam.x);

        let half_size = NUM_CASCADES*n*n;
        let read_base = uint(p.foam.w+0.5)*half_size + c*n*n;
        let write_base = (1u-uint(p.foam.w+0.5))*half_size + c*n*n;
        let fi = gid.y*n+gid.x;
        var history = foam_data[read_base+fi];
        if (p.time.y != 0.0 || p.time.z != 0.0) {
            let src = float2(gid.xy) - p.time.yz/(p.tile.xy/float(n));
            let base = floor(src);
            let f = src-base;
            let ni = int(n);
            let x0 = uint(((int(base.x)%ni)+ni)%ni);
            let y0 = uint(((int(base.y)%ni)+ni)%ni);
            let x1 = (x0+1u)%n;
            let y1 = (y0+1u)%n;
            let a = foam_data[read_base+y0*n+x0];
            let b = foam_data[read_base+y0*n+x1];
            let d0 = foam_data[read_base+y1*n+x0];
            let d1 = foam_data[read_base+y1*n+x1];
            history = lerp(lerp(a,b,f.x),lerp(d0,d1,f.x),f.y);
        }
        var foam = history*exp(-p.foam.z)+foam_factor*p.foam.y;
        foam = clamp(foam,0.0,1.0);
        foam_data[write_base+fi]=foam;
        let gradient = float2(dhy_dx,dhy_dz)/(float2(1.0)+abs(float2(dhx_dx,dhz_dz)));
        normal_map[int3(int2(gid.xy), int(c))] = float4(gradient,dhx_dx,foam);
    }
}
