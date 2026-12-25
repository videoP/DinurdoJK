// Sparks of the enhanced saber marks: sprites over the Ninja ember pool
// (kinds 3 and 4 of ninja_embers.slang), coloured as cooling metal.
struct EmberParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 color;
    float4 size_mass_drag_kind;
    float4 anchor;
};

struct SparkView {
    column_major float4x4 view_proj;
    float4 eye;
};
[[vk::binding(0, 0)]] ConstantBuffer<SparkView> view : register(b0, space0);

struct EmberDraw {
    float4 frame_scale;
    float4 sprite;
};
[[vk::binding(0, 1)]] StructuredBuffer<EmberParticle> ember_particles : register(t0, space1);
[[vk::binding(1, 1)]] ConstantBuffer<EmberDraw> ember_draw : register(b1, space1);

struct SparkVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float3 color : TEXCOORD1;
};

float3 render_axes(float3 v) { return float3(v.x, v.z, -v.y); }

// White-yellow at the blade, orange in flight, dull red before it goes out.
float3 spark_color(float t) {
    let hot = float3(4.2, 3.1, 1.25);
    let mid = float3(3.2, 1.25, 0.16);
    let cold = float3(1.1, 0.14, 0.01);
    return t < 0.35 ? lerp(hot, mid, t / 0.35) : lerp(mid, cold, (t - 0.35) / 0.65);
}

[shader("vertex")]
SparkVertex saber_spark_vertex(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
    static const float2 corners[6] = {
        float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0),
        float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0),
    };
    let particle = ember_particles[instance];
    let drop = particle.size_mass_drag_kind.w > 3.5;
    let t = saturate(particle.position_age.w / max(particle.velocity_lifetime.w, 1e-3));
    let units = ember_draw.sprite.y;
    let centre = (ember_draw.frame_scale.xyz + render_axes(particle.position_age.xyz) * ember_draw.frame_scale.w) / units;
    let velocity = render_axes(particle.velocity_lifetime.xyz) * ember_draw.frame_scale.w / units;
    let speed = length(velocity);
    let to_eye = view.eye.xyz - centre;
    let distance = max(length(to_eye), 1.0);
    let face = to_eye / distance;
    // Never thinner than about a pixel; the colour pays for the extra width.
    let authored = particle.size_mass_drag_kind.x * ember_draw.sprite.x * (1.0 - 0.55 * t);
    let width = max(authored, distance * 0.0011);
    // Streak: the path flown during a short exposure.
    let length_units = width + min(speed * (drop ? 0.008 : 0.014), 3.2);
    var along = speed > 1e-3 ? velocity / speed : float3(0.0, 1.0, 0.0);
    var side = cross(along, face);
    side = dot(side, side) > 1e-6 ? normalize(side) : normalize(cross(face, float3(0.0, 1.0, 0.0)) + float3(1e-4, 0.0, 0.0));
    let uv = corners[vertex];
    let world = centre + side * ((uv.x - 0.5) * width * 2.0) + along * ((uv.y - 0.5) * (length_units + width));
    let twinkle = 0.75 + 0.5 * frac(sin(float(asuint(particle.velocity_lifetime.w) & 0xffffu)) * 43.7);
    SparkVertex result;
    result.position = mul(view.view_proj, float4(world, 1.0));
    result.uv = uv;
    result.color = spark_color(drop ? t * 0.75 : t) * twinkle * min(authored / width, 1.0) * (1.0 - smoothstep(0.85, 1.0, t))
        // One that flies past the camera would cover half the screen.
        * smoothstep(8.0, 32.0, distance);
    return result;
}

[shader("fragment")]
float4 saber_spark_fragment(SparkVertex input) : SV_Target0 {
    let q = abs(input.uv * 2.0 - 1.0);
    // Bright head at the leading end, a tail behind it.
    let across = saturate(1.0 - q.x);
    let ends = 1.0 - smoothstep(0.55, 1.0, q.y);
    let mask = across * sqrt(across) * ends * lerp(0.45, 1.0, input.uv.y);
    return float4(input.color * mask, 1.0);
}
