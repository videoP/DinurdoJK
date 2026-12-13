OpticalSample capture_sample(float2 uv, float depth, float3 sample_color) {
    let h = mul(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), depth, 1.0), optics.inverse_view_projection);
    let world = h.xyz / h.w;
    let delta = world - optics.eye.xyz;
    let ray_length = length(delta);
    
    
    let world_dx = ddx(world);
    let world_dy = ddy(world);
    var color = sample_color;
    g_span_count = 0u;
    g_eye_depth = 0.0;
    
    
    let caustic_limit = optics.caustic_tuning.w;
    
    
    
    let caustic_sun_eligible = ocean.sun_direction_intensity.w > 0.001 || optics.procedural_params.w > 0.5;
    let caustic_receiver_in_range = optics.params.z > 0.0 && depth > 0.0 && caustic_sun_eligible &&
        (caustic_limit <= 0.0 || ray_length < caustic_limit);
    var bottom_depth = 0.0;
    for (var i = 0u; i < select(JKA_SUBMERGED_FOG, 0u, min(uint(optics.params.w), 8u)); i += 1u) {
        let lo = optics.minimum[i].xyz;
        let hi = optics.maximum[i].xyz;
        let slot = int(round(optics.minimum[i].w)) - 1;
        
        
        
        
        let candidate_hi = select(JKA_HYBRID_WAVE, float3(hi.x, hi.y + 4096.0, hi.z), hi);
        let receiver_margin = float3(CAUSTIC_RECEIVER_MARGIN);
        if (caustic_receiver_in_range && all(world >= lo - receiver_margin)
            && all(world <= candidate_hi + receiver_margin)
            && ocean_mask_contains(slot, world.xz)) {
            bottom_depth = max(bottom_depth, max(jka_wave_height(world.xz, hi.y) - world.y, 0.0));
        }
    }
    
    
    
    
    
    
    
    if (caustic_receiver_in_range && bottom_depth > 2.0) {
        
        let own_margin = float2(CAUSTIC_RECEIVER_MARGIN);
        let own_water = ocean.authored_plane.x < 0.5 || (all(world.xz >= ocean.authored_bounds.xy - own_margin) && all(world.xz <= ocean.authored_bounds.zw + own_margin));
        let sun = normalize(-ocean.sun_direction_intensity.xyz);
        if (own_water && sun.y > 0.05) {
            let normal_cross = cross(world_dx, world_dy);
            let normal_length = length(normal_cross);
            
            
            if (normal_length > 0.000001) {
                let scene_normal = normal_cross / normal_length;
                let world_pixel_span = max(length(world_dx), length(world_dy));
                let viewport = float2(wp_dims(scene_color));
                let expected_pixel_span = max(ray_length * 4.0 / max(min(viewport.x, viewport.y), 1.0), 0.25);
                let caustic_surface_confidence = 1.0 - smoothstep(
                    expected_pixel_span * 4.0,
                    expected_pixel_span * 12.0,
                    world_pixel_span,
                );
                let refracted = refract(-sun, float3(0.0, 1.0, 0.0), 1.0 / 1.333);
                
                
                
                var focus = 0.0;
                if (optics.procedural_params.w > 0.5) {
                    
                    
                    let surface = world.xz - refracted.xz * bottom_depth / max(-refracted.y, 0.1);
                    focus = (animated_caustics(surface) - 0.26) * 1.75 * optics.procedural_params.w;
                } else {
                    let density = max(optics.caustic_tuning.x, 1.0);
                    let surface = (world.xz - refracted.xz * bottom_depth / max(-refracted.y, 0.1)) * density;
                    let step = 8.0 / density;
                    var divergence = 0.0;
                    if (optics.caustic_tuning.z > 0.5) {
                        let c = slopes(surface);
                        let sx = slopes(surface + float2(step, 0.0));
                        let sz = slopes(surface + float2(0.0, step));
                        divergence = ((sx.x - c.x) + (sz.y - c.y)) / step;
                    } else {
                        let dx = (slopes(surface + float2(step,0.0)) - slopes(surface - float2(step,0.0))) / (2.0*step);
                        let dz = (slopes(surface + float2(0.0,step)) - slopes(surface - float2(0.0,step))) / (2.0*step);
                        divergence = dx.x + dz.y;
                    }
                    focus = clamp(1.0 / max(0.25, 1.0 + bottom_depth * 0.25 * divergence) - 1.0, -0.4, 2.0);
                }
                let fade = exp2(-4.321928 * bottom_depth / max(optics.fog.w, 1.0));
                
                
                let tuned_focus = min(focus, 0.0) + max(focus, 0.0) * optics.caustic_tuning.y;
                
                
                var range_fade = 1.0;
                if (caustic_limit > 0.0) {
                    range_fade = 1.0 - smoothstep(caustic_limit * 0.75, caustic_limit, ray_length);
                }
                let caustic = tuned_focus * optics.params.z * fade * range_fade * abs(dot(scene_normal, sun)) * select(optics.procedural_params.w > 0.5, max(min(ocean.sun_direction_intensity.w, 1.0), 0.25), min(ocean.sun_direction_intensity.w, 1.0));
                
                let caustic_multiplier = max(1.0 + caustic, 0.65);
                color *= lerp(1.0, caustic_multiplier, caustic_surface_confidence);
            }
        }
    }
    let receiver_color = float4(color, 1.0);
    var wp_out: OpticalSample = (OpticalSample)0;
    wp_out.color = float4(color, 1.0);
    wp_out.depth = select(depth <= 0.0, 1000000.0, max(dot(delta, optics.forward.xyz), 0.0));
    wp_out.water_distance = 0.0;
    wp_out.receiver = receiver_color;
    return wp_out;
}
