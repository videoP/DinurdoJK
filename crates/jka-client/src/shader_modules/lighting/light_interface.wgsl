// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section PointLight
struct PointLight {
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
    emitter: vec4<f32>, // xyz normal/direction; w: -1 segment, 0 point, 1/2 area, 3 spot
    shape: vec4<f32>,   // spot: x inner cone cos, y outer cone cos
    shadow: vec4<f32>,
};
// @djk-endsection

// @djk-section ClusterRecord
struct ClusterRecord {
    count: u32,
    indices: array<u32, 64>,
};
// @djk-endsection

// @djk-section emitter_visibility
fn emitter_visibility(light: PointLight, direction_to_light: vec3<f32>) -> f32 {
    // Runtime spot/projected light. direction_to_light points receiver->source,
    // so -direction_to_light is the emitted ray direction source->receiver.
    if (light.shadow.w >= 0.5 && light.emitter.w > 2.5) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if (inner - outer <= 1.0e-5) {
            return select(0.0, 1.0, cone_cos >= inner);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if (light.emitter.w < 0.5) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if (light.emitter.w > 1.5) {
        return abs(facing);
    }
    return max(facing, 0.0);
}
// Rectangular area emitters (q3map2 surfacelight fixtures in Fully Realtime).
// Packed into the area light without changing PointLight:
//   shadow.w = -half_x (static lights only compare it with 0.5),
//   emitter.xyz = normal * half_y (consumers normalize it),
//   emitter.w = kind (1 one-sided, 2 two-sided) + 0.25 + 0.2 * angle / tau,
//   position = rectangle centre + normal * 8 (the fixture nudge).
// The angle turns the first quad_light_basis axis to the rectangle's x
// axis; renderer::lighting::state encodes it with the same basis.
fn quad_light(light: PointLight) -> bool {
    return light.shadow.w < -0.5 && light.emitter.w >= 0.5 && light.emitter.w < 2.5;
}

// Duff et al. 2017 branchless orthonormal basis.
fn quad_light_basis_x(n: vec3<f32>) -> vec3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return vec3<f32>(1.0 + s * n.x * n.x * a, s * n.x * n.y * a, -s * n.x);
}

fn quad_light_basis_y(n: vec3<f32>) -> vec3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return vec3<f32>(n.x * n.y * a, s + n.y * n.y * a, -n.y);
}

// LTC (Heitz et al. 2016, ltc_code IntegrateEdgeVec): the edge term of the
// cosine-weighted solid angle of a spherical polygon, fitted acos(x)/sin.
fn quad_light_edge(v1: vec3<f32>, v2: vec3<f32>) -> vec3<f32> {
    let x = dot(v1, v2);
    let y = abs(x);
    let a = 0.8543985 + (0.4965155 + 0.0145206 * y) * y;
    let b = 3.4175940 + (4.1616724 + y) * y;
    let v = a / b;
    let theta_sintheta = select(0.5 * inverseSqrt(max(1.0 - x * x, 1.0e-7)) - v, v, x > 0.0);
    return cross(v1, v2) * theta_sintheta;
}

fn quad_light_horizon(a: vec3<f32>, b: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let da = dot(a, n);
    let db = dot(b, n);
    return a + (b - a) * (da / (da - db));
}

fn quad_light_clipped_edge(a: vec3<f32>, b: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let da = dot(a, n);
    let db = dot(b, n);
    if (da <= 0.0 && db <= 0.0) {
        return vec3<f32>(0.0);
    }
    if (da > 0.0 && db > 0.0) {
        return quad_light_edge(normalize(a), normalize(b));
    }
    let crossing = a + (b - a) * (da / (da - db));
    if (da > 0.0) {
        return quad_light_edge(normalize(a), normalize(crossing));
    }
    return quad_light_edge(normalize(crossing), normalize(b));
}

// Diffuse form factor of the light's rectangle at p with normal n: LTC with
// the identity transform, i.e. Lambert's polygon formula, which is what
// q3map2's PointToPolygonFormFactor integrates for surfacelights. The
// rectangle is clipped to the receiver's horizon first.
fn quad_light_form_factor(light: PointLight, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let ln = normalize(light.emitter.xyz);
    let half_y = length(light.emitter.xyz);
    let half_x = -light.shadow.w;
    let center = light.position_radius.xyz - ln * 8.0;
    if (light.emitter.w < 1.5 && dot(p - center, ln) <= 0.0) {
        return 0.0;
    }
    let angle = (fract(light.emitter.w) - 0.25) * (6.28318530718 / 0.2);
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
    if (!h0 && !h1 && !h2 && !h3) {
        return 0.0;
    }
    // Each edge clipped to the horizon, plus the horizon edge that closes the
    // clipped polygon (from where it leaves to where it re-enters).
    var sum = quad_light_clipped_edge(c0, c1, n) + quad_light_clipped_edge(c1, c2, n)
        + quad_light_clipped_edge(c2, c3, n) + quad_light_clipped_edge(c3, c0, n);
    if (!(h0 && h1 && h2 && h3)) {
        var leave = vec3<f32>(0.0);
        var enter = vec3<f32>(0.0);
        if (h0 && !h1) { leave = quad_light_horizon(c0, c1, n); }
        if (!h0 && h1) { enter = quad_light_horizon(c0, c1, n); }
        if (h1 && !h2) { leave = quad_light_horizon(c1, c2, n); }
        if (!h1 && h2) { enter = quad_light_horizon(c1, c2, n); }
        if (h2 && !h3) { leave = quad_light_horizon(c2, c3, n); }
        if (!h2 && h3) { enter = quad_light_horizon(c2, c3, n); }
        if (h3 && !h0) { leave = quad_light_horizon(c3, c0, n); }
        if (!h3 && h0) { enter = quad_light_horizon(c3, c0, n); }
        sum += quad_light_edge(normalize(leave), normalize(enter));
    }
    return abs(dot(sum, n));
}

// q3map2 surfacelight radiance value * formFactorValueScale * areaScale / 255
// spread over the fitted rectangle. color_intensity.a keeps the smooth area
// intensity the other consumers use (state.rs); recover photons / 255 from it.
fn quad_light_radiance(light: PointLight, distance_to_light: f32) -> f32 {
    let quarter = max(light.position_radius.w * 0.25, 16.0);
    let intensity = light.color_intensity.a * quarter * quarter * (0.75 * 0.75 * 0.35);
    let area = 4.0 * max(-light.shadow.w, 1.0) * max(length(light.emitter.xyz), 1.0);
    // Fade the last few percent of the cut-off radius instead of a step.
    let x = distance_to_light / max(light.position_radius.w, 1.0);
    let x2 = x * x;
    let x4 = x2 * x2;
    return 3.0 * intensity / area * clamp(1.0 - x4 * x4, 0.0, 1.0);
}
// @djk-endsection
