// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/point_lights.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.






static const float INV_PI = 0.3183098861837907;

static const float NEAREST = 1.0;


static const float NO_GLINT = 40.0;


static const float FAINT = 1e-3;


static const int SEEN_STEPS = 16;
static const int SEEN_BATCH = 4;


static const float SEEN_RISE = 5.0;

static const float SEEN_CLEARANCE = 4.0;

static const float SEEN_BIAS = 0.5;



static const float SEEN_DEPTH = 30.0;
static const float SEEN_DEPTH_SHARE = 0.05;



struct LightShares {
    float3 glint;
    float3 into_water;
    float3 foam;
    float least;
};struct SeaLights {
    float3 glint;
    float3 into_water;
    float3 foam;
};struct LightFrame {
    float3 along;
    float3 across;
    float2 inverse_spread;
};LightFrame light_frame(float3 normal, float2 variances, float2 wind) {
    let flat_wind = float3(wind.x, 0.0, wind.y);
    let along = normalize(flat_wind - normal * dot(normal, flat_wind));
    return LightFrame(along, cross(normal, along), 1.0 / (variances + float2(SUN_DISC_VARIANCE)));
}



float light_dither(float2 pixel) {
    let f = float(camera.frame % 64u) * 5.588238;
    let p = floor(pixel) + float2(f, f);
    return frac(52.9829189 * frac(dot(p, float2(0.06711056, 0.00583715))));
}





bool light_seen(Texture2D<float> depth, float3 world, float3 light, float dither) {
    let origin = (camera.view * float4(curved(world), 1.0)).xyz;
    let span = (camera.view * float4(curved(light + float3(0.0, SEEN_RISE, 0.0)), 1.0)).xyz - origin;
    let length_total = length(span);
    if (length_total <= SEEN_CLEARANCE) {
        return true;
    }
    
    var reach = 1.0 - SEEN_CLEARANCE / length_total;
    let near = -camera.near * 1.001;
    if (origin.z + span.z * reach > near) {
        reach = (near - origin.z) / span.z;
    }
    
    let clip_origin = mul(float4(origin, 1.0), camera.projection);
    let clip_span = mul(float4(span, 0.0), camera.projection) * reach;
    let size = float2(wp_dims(depth));
    
    for (var first = 0; first < SEEN_STEPS; first += SEEN_BATCH) {
        var alongs = float4(0.0);
        var depths = float4(0.0);
        for (var k = 0; k < SEEN_BATCH; k++) {
            let place = (float(first + k) + dither) / float(SEEN_STEPS);
            let t = 1.0 - place * place;
            let clip = clip_origin + clip_span * t;
            let ndc = clip.xy / clip.w;
            
            alongs[k] = select(abs(ndc.x) >= 1.0 || abs(ndc.y) >= 1.0, -1.0, -(origin.z + span.z * reach * t));
            let texel = clamp(int2(float2(ndc.x * 0.5 + 0.5, ndc.y * -0.5 + 0.5) * size), int2(0),
                int2(size) - int2(1));
            depths[k] = wp_load(depth, texel, 0);
        }
        for (var k = 0; k < SEEN_BATCH; k++) {
            let scene = camera.near * camera.far / (depths[k] * (camera.far - camera.near) + camera.near);
            let behind = alongs[k] - scene;
            if (scene < camera.far * 0.999 && behind > SEEN_BIAS && behind < max(SEEN_DEPTH, alongs[k] * SEEN_DEPTH_SHARE)) {
                return false;
            }
        }
    }
    return true;
}




SeaLights sea_point_light(PointLight light, LightFrame frame, float3 world, float3 normal, float3 view, float2 variances, float2 wind, Texture2D<float> depth, float dither, LightShares shares) {
    var wp_out = SeaLights(float3(0.0), float3(0.0), float3(0.0));
    let to_light = light.position.xyz - world;
    let squared = max(dot(to_light, to_light), NEAREST * NEAREST);
    let inverse_distance = rsqrt(squared);
    let direction = to_light * inverse_distance;
    if (direction.y <= 0.0) {
        return wp_out;
    }
    var irradiance = light.color.rgb * (inverse_distance * inverse_distance);
    if (dot(light.cone.xyz, light.cone.xyz) > 0.5) {
        let inner = lerp(light.cone.w, 1.0, 0.15);
        irradiance *= smoothstep(light.cone.w, inner, dot(light.cone.xyz, -direction));
        if (light.position.w > 0.0) {
            let ratio = sqrt(squared) / light.position.w;
            let window = clamp(1.0 - ratio * ratio * ratio * ratio, 0.0, 1.0);
            irradiance *= window * window;
        }
    }
    if (dot(irradiance, float3(0.2126, 0.7152, 0.0722)) > FAINT) {
        wp_out.into_water = irradiance * (direction.y * (1.0 - schlick(direction.y)));
        let facing = max((dot(normal, direction) + FOAM_WRAP) / (1.0 + FOAM_WRAP), 0.0);
        wp_out.foam = irradiance * (facing * (FOAM_SUN * INV_PI) * FOAM_ALBEDO);
    }
    
    
    let halfway = direction + view;
    let rise = max(dot(normal, halfway), 1e-6);
    let slope_along = dot(halfway, frame.along) / rise;
    let slope_across = dot(halfway, frame.across) / rise;
    let deviations = slope_along * slope_along * frame.inverse_spread.x
        + slope_across * slope_across * frame.inverse_spread.y;
    if (deviations <= NO_GLINT) {
        let spread = variances + float2(SUN_DISC_VARIANCE);
        let half_vector = normalize(halfway);
        let cosine = max(dot(normal, half_vector), 1e-3);
        let to_view = dot(normal, view);
        let to_light_facing = dot(normal, direction);
        let view_heading = normalize(float2(view.x, view.z) + float2(1e-6, 0.0));
        let light_heading = normalize(float2(direction.x, direction.z) + float2(1e-6, 0.0));
        let masking = 1.0 / (1.0 + beckmann_lambda(to_view, azimuth_variance(spread, wind, view_heading))
            + beckmann_lambda(to_light_facing, azimuth_variance(spread, wind, light_heading)));
        let above = smoothstep(0.0, 0.02, to_light_facing) * smoothstep(-0.02, 0.03, direction.y);
        let cosine2 = cosine * cosine;
        let density = exp(deviations * -0.5) / (sqrt(spread.x * spread.y) * 2.0 * PI);
        wp_out.glint = irradiance * (schlick(dot(view, half_vector)) * density * masking * above
            / (max(to_view, 0.01) * (cosine2 * cosine2) * 4.0));
    }
    let shown = wp_out.glint * shares.glint + wp_out.into_water * shares.into_water + wp_out.foam * shares.foam;
    if (dot(shown, float3(0.2126, 0.7152, 0.0722)) > shares.least && !light_seen(depth, world, light.position.xyz, dither)) {
        return SeaLights(float3(0.0), float3(0.0), float3(0.0));
    }
    return wp_out;
}


