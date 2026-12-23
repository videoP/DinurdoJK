// Acoustic analysis only: read the existing solved presentation fields, not
// the optical waves or view-dependent spray particles. World XY/Z in cm.

struct Body {
    float4 origin;
    float4 grid;
};

[[vk::binding(0, 0)]] ConstantBuffer<Body> body : register(b0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> water : register(t1, space0);

[[vk::binding(7, 0)]] Texture2D<float4> foam : register(t7, space0);

[[vk::binding(0, 1)]] ConstantBuffer<float4> area : register(b0, space1);

[shader("vertex")]
float4 vs(uint i : SV_VulkanVertexID) : SV_Position {
    return float4(float((i << 1u) & 2u) * 2.0 - 1.0, float(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}

struct Metrics {
    [[vk::location(0)]] float4 a : TEXCOORD0;
    [[vk::location(1)]] float4 b : TEXCOORD1;
};

Metrics djk_make_Metrics(float4 v_a, float4 v_b) { Metrics r = (Metrics)0; r.a = v_a; r.b = v_b; return r; }

[shader("fragment")]
Metrics fs(float4 p : SV_Position) {
    let bin = float2(floor(p.x), float(uint(p.y) % 16u));
    let dim = int2(textureDimensions(water));
    let dx = body.grid.xy / float2(dim);
    let foam_dim = int2(textureDimensions(foam));
    var count = 0.0;
    var sum = float4(0.0);
    var center = float2(0.0);
    var fall = 0.0;
    var peak_fall = 0.0;
    let samples = int(clamp(ceil(area.z / max(min(dx.x, dx.y), 1.0)), 6.0, 12.0));


    for (var y = 0; y < samples; y++) { for (var x = 0; x < samples; x++) {
            let offset = (float2(float(x), float(y)) + 0.5) / float(samples);
            let world = area.xy + (bin + offset) * area.z;
            let uv = (world - body.origin.xy) / body.grid.xy + 0.5;
            let at = int2(floor(uv * float2(dim)));
            if (any(at < int2(1)) || any(at >= dim - int2(1))) { continue; }
            let a = textureLoad(water, at, 0);
            if (!(a.y > 1.0) || abs(a.x) > 65500.0 || any(abs(a.zw) > float2(20000.0))) { continue; }
            let speed = length(a.zw) * 0.01;
            let f = textureLoad(foam, clamp(int2(uv * float2(foam_dim)), int2(0), foam_dim - int2(1)), 0).r;
            var grad_x = float2(0.0);
            var grad_y = float2(0.0);
            var n_x = 0.0;
            var n_y = 0.0;
            var drop = 0.0;
            var jump = 0.0;
            let fr = speed / sqrt(9.81 * max(a.y * 0.01, 0.01));
            for (var k = 0; k < 4; k++) {
                int2 offs[4] = {int2(1,0), int2(-1,0), int2(0,1), int2(0,-1)};
                let off = offs[k];
                let b = textureLoad(water, at + off, 0);
                if (!(b.y > 1.0) || abs(b.x) > 65500.0 || any(abs(b.zw) > float2(20000.0))) { continue; }
                let dir = float2(off);
                let delta = (b.zw - a.zw) * dir.x / max(dx.x, 1.0);
                if (off.x != 0) { grad_x += delta; n_x += 1.0; }
                else { grad_y += (b.zw - a.zw) * dir.y / max(dx.y, 1.0); n_y += 1.0; }

                let incoming = max(0.0, dot(b.zw, -dir)) * 0.01;
                let h = max(0.0, (b.x - a.x) * 0.01);
                let slope = max(0.0, (b.x - a.x) / max(dot(abs(dir), dx), 1.0));
                drop = max(drop, smoothstep(0.18, 0.8, h) * smoothstep(0.3, 1.2, slope) * smoothstep(0.35, 1.8, incoming));
                let up_fr = incoming / sqrt(9.81 * max(b.y * 0.01, 0.01));
                jump = max(jump, smoothstep(0.9, 1.6, up_fr) * (1.0 - smoothstep(0.65, 1.05, fr)) * smoothstep(0.35, 1.8, incoming));
            }
            grad_x /= max(n_x, 1.0);
            grad_y /= max(n_y, 1.0);
            let curl = smoothstep(0.3, 4.0, abs(grad_x.y - grad_y.x));
            let strain = length(float3(grad_x.x, grad_y.y, (grad_x.y + grad_y.x) * 0.7071));
            let agitation = max(max(smoothstep(0.4, 5.0, strain), curl * 0.65), clamp(f, 0.0, 1.0) * 0.7);
            count += 1.0;
            center += offset;
            sum += float4(body.origin.z + a.x, speed, max(agitation, jump), max(curl, jump));
            fall += drop;
            peak_fall = max(peak_fall, drop);
    }}
    let denom = max(count, 1.0);

    return djk_make_Metrics(float4(sum.xyz / denom, count / float(samples*samples)),
    float4(sum.w / denom, clamp(max(fall / denom * 3.0, peak_fall * 0.5), 0.0, 1.0), center / denom));
}
