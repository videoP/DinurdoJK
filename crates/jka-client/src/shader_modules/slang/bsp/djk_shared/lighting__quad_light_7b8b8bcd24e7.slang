

bool quad_light(PointLight light) {
return light.shadow.w < -0.5 && light.emitter.w >= 0.5 && light.emitter.w < 2.5;
}


float3 quad_light_basis_x(float3 n) {
let s = djk_select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return float3(1.0 + s * n.x * n.x * a, s * n.x * n.y * a, -s * n.x);
}


float3 quad_light_basis_y(float3 n) {
let s = djk_select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return float3(n.x * n.y * a, s + n.y * n.y * a, -n.y);
}


float3 quad_light_edge(float3 v1, float3 v2) {
let x = dot(v1, v2);
    let y = abs(x);
    let a = 0.8543985 + (0.4965155 + 0.0145206 * y) * y;
    let b = 3.4175940 + (4.1616724 + y) * y;
    let v = a / b;
    let theta_sintheta = djk_select(0.5 * rsqrt(max(1.0 - x * x, 1.0e-7)) - v, v, x > 0.0);
    return cross(v1, v2) * theta_sintheta;
}


float3 quad_light_horizon(float3 a, float3 b, float3 n) {
let da = dot(a, n);
    let db = dot(b, n);
    return a + (b - a) * (da / (da - db));
}


float3 quad_light_clipped_edge(float3 a, float3 b, float3 n) {
let da = dot(a, n);
    let db = dot(b, n);
    if ((da <= 0.0 && db <= 0.0)) {
        return float3(0.0);
    }
    if ((da > 0.0 && db > 0.0)) {
        return quad_light_edge(normalize(a), normalize(b));
    }
    let crossing = a + (b - a) * (da / (da - db));
    if ((da > 0.0)) {
        return quad_light_edge(normalize(a), normalize(crossing));
    }
    return quad_light_edge(normalize(crossing), normalize(b));
}


float quad_light_form_factor(PointLight light, float3 p, float3 n) {
let ln = normalize(light.emitter.xyz);
    let half_y = length(light.emitter.xyz);
    let half_x = -light.shadow.w;
    let center = light.position_radius.xyz - ln * 8.0;
    if ((light.emitter.w < 1.5 && dot(p - center, ln) <= 0.0)) {
        return 0.0;
    }
    let angle = (frac(light.emitter.w) - 0.25) * (6.28318530718 / 0.2);
    let tx = quad_light_basis_x(ln) * cos(angle) + quad_light_basis_y(ln) * sin(angle);
    let ex = tx * half_x;
    let ey = cross(ln, tx) * half_y;
    let d = center - p;
    let c0 = d - ex - ey;
    let c1 = d + ex - ey;
    let c2 = d + ex + ey;
    let c3 = d - ex + ey;
    let h0 = dot(c0, n) > 0.0;
    let h1 = dot(c1, n) > 0.0;
    let h2 = dot(c2, n) > 0.0;
    let h3 = dot(c3, n) > 0.0;
    if ((!h0 && !h1 && !h2 && !h3)) {
        return 0.0;
    }
    
    
    var sum = quad_light_clipped_edge(c0, c1, n) + quad_light_clipped_edge(c1, c2, n)
        + quad_light_clipped_edge(c2, c3, n) + quad_light_clipped_edge(c3, c0, n);
    if ((!(h0 && h1 && h2 && h3))) {
        var leave = float3(0.0);
        var enter = float3(0.0);
        if ((h0 && !h1)) { leave = quad_light_horizon(c0, c1, n); }
        if ((!h0 && h1)) { enter = quad_light_horizon(c0, c1, n); }
        if ((h1 && !h2)) { leave = quad_light_horizon(c1, c2, n); }
        if ((!h1 && h2)) { enter = quad_light_horizon(c1, c2, n); }
        if ((h2 && !h3)) { leave = quad_light_horizon(c2, c3, n); }
        if ((!h2 && h3)) { enter = quad_light_horizon(c2, c3, n); }
        if ((h3 && !h0)) { leave = quad_light_horizon(c3, c0, n); }
        if ((!h3 && h0)) { enter = quad_light_horizon(c3, c0, n); }
        sum += quad_light_edge(normalize(leave), normalize(enter));
    }
    return abs(dot(sum, n));
}


float quad_light_radiance(PointLight light, float distance_to_light) {
let quarter = max(light.position_radius.w * 0.25, 16.0);
    let intensity = light.color_intensity.a * quarter * quarter * (0.75 * 0.75 * 0.35);
    let area = 4.0 * max(-light.shadow.w, 1.0) * max(length(light.emitter.xyz), 1.0);
    
    let x = distance_to_light / max(light.position_radius.w, 1.0);
    let x2 = x * x;
    let x4 = x2 * x2;
    return 3.0 * intensity / area * clamp(1.0 - x4 * x4, 0.0, 1.0);
}


bool direct_light_source_enabled(PointLight light) {
if (light.shape.w < -0.5) {return false;}
    if (light.shape.w > 0.5) { return true; }
    let is_area_light = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
    if ((is_area_light)) {
        return ENABLE_AREA_LIGHTS;
    }
    if ((ENABLE_POINT_LIGHTS)) {
        
        
        if ((ENABLE_MAP_LIGHT_SIMULATION
            && (ENABLE_LEGACY_DLIGHTS || ENABLE_VERTEX_DLIGHTS)
            && light.shadow.w >= 0.5)) {
            return false;
        }
        return true;
    }
    return false;
}
