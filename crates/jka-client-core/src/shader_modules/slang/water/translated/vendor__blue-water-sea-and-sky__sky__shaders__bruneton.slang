// WP04 translated source fragment: vendor/blue-water-sea-and-sky/sky/shaders/bruneton.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


static const float PI = 3.14159265358979323846;


static const int TRANSMITTANCE_TEXTURE_WIDTH = 256;
static const int TRANSMITTANCE_TEXTURE_HEIGHT = 64;
static const int SCATTERING_TEXTURE_R_SIZE = 32;
static const int SCATTERING_TEXTURE_MU_SIZE = 128;
static const int SCATTERING_TEXTURE_MU_S_SIZE = 32;
static const int SCATTERING_TEXTURE_NU_SIZE = 8;
static const int IRRADIANCE_TEXTURE_WIDTH = 64;
static const int IRRADIANCE_TEXTURE_HEIGHT = 16;



struct DensityProfileLayer {
    float width;
    float exp_term;
    float exp_scale;
    float linear_term;
    float constant_term;
    float padding_a;
    float padding_b;
    float padding_c;
};struct DensityProfile {
    DensityProfileLayer lower;
    DensityProfileLayer upper;
};struct AtmosphereParameters {
    float3 solar_irradiance;
    float sun_angular_radius;
    float bottom_radius;
    float top_radius;
    float mie_phase_function_g;
    float mu_s_min;
    float3 rayleigh_scattering;
    float padding_a;
    float3 mie_scattering;
    float padding_b;
    float3 mie_extinction;
    float padding_c;
    float3 absorption_extinction;
    float padding_d;
    float3 ground_albedo;
    float padding_e;
    DensityProfile rayleigh_density;
    DensityProfile mie_density;
    DensityProfile absorption_density;
};float clamp_cosine(float mu) {
    return clamp(mu, -1.0, 1.0);
}

float clamp_distance(float d) {
    return max(d, 0.0);
}

float clamp_radius(AtmosphereParameters atmosphere, float r) {
    return clamp(r, atmosphere.bottom_radius, atmosphere.top_radius);
}

float safe_sqrt(float a) {
    return sqrt(max(a, 0.0));
}

float distance_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu) {
    let discriminant = r * r * (mu * mu - 1.0) + atmosphere.top_radius * atmosphere.top_radius;
    return clamp_distance(-r * mu + safe_sqrt(discriminant));
}

float distance_to_bottom_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu) {
    let discriminant = r * r * (mu * mu - 1.0) + atmosphere.bottom_radius * atmosphere.bottom_radius;
    return clamp_distance(-r * mu - safe_sqrt(discriminant));
}

bool ray_intersects_ground(AtmosphereParameters atmosphere, float r, float mu) {
    return mu < 0.0 && r * r * (mu * mu - 1.0) + atmosphere.bottom_radius * atmosphere.bottom_radius >= 0.0;
}

float get_texture_coord_from_unit_range(float x, int texture_size) {
    return 0.5 / float(texture_size) + x * (1.0 - 1.0 / float(texture_size));
}

float2 get_transmittance_texture_uv_from_r_mu(AtmosphereParameters atmosphere, float r, float mu) {
    
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    
    let rho = safe_sqrt(r * r - atmosphere.bottom_radius * atmosphere.bottom_radius);
    
    let d = distance_to_top_atmosphere_boundary(atmosphere, r, mu);
    let d_min = atmosphere.top_radius - r;
    let d_max = rho + h;
    let x_mu = (d - d_min) / (d_max - d_min);
    let x_r = rho / h;
    return float2(
        get_texture_coord_from_unit_range(x_mu, TRANSMITTANCE_TEXTURE_WIDTH),
        get_texture_coord_from_unit_range(x_r, TRANSMITTANCE_TEXTURE_HEIGHT),
    );
}

float3 transmittance_texel(Texture2D<float4> transmittance_texture, int2 coord) {
    let top = int2(TRANSMITTANCE_TEXTURE_WIDTH - 1, TRANSMITTANCE_TEXTURE_HEIGHT - 1);
    return wp_load(transmittance_texture, clamp(coord, int2(0), top), 0).rgb;
}




float3 get_optical_depth_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu) {
    let uv = get_transmittance_texture_uv_from_r_mu(atmosphere, r, mu);
    let size = float2(float(TRANSMITTANCE_TEXTURE_WIDTH), float(TRANSMITTANCE_TEXTURE_HEIGHT));
    let coord = uv * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let i = int2(base);
    let t_a = transmittance_texel(transmittance_texture, i);
    let t_b = transmittance_texel(transmittance_texture, i + int2(1, 0));
    let t_c = transmittance_texel(transmittance_texture, i + int2(0, 1));
    let t_d = transmittance_texel(transmittance_texture, i + int2(1, 1));
    return lerp(lerp(t_a, t_b, f.x), lerp(t_c, t_d, f.x), f.y);
}

float3 get_transmittance_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu) {
    return exp(-get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu));
}



float3 get_transmittance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu, float d, bool ray_r_mu_intersects_ground) {
    let r_d = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_d = clamp_cosine((r * mu + d) / r_d);
    if (ray_r_mu_intersects_ground) {
        return exp(-max(
            get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r_d, -mu_d)
                - get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, -mu),
            float3(0.0),
        ));
    }
    return exp(-max(
        get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu)
            - get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r_d, mu_d),
        float3(0.0),
    ));
}

float3 get_transmittance_to_sun(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu_s) {
    let sin_theta_h = atmosphere.bottom_radius / r;
    let cos_theta_h = -sqrt(max(1.0 - sin_theta_h * sin_theta_h, 0.0));
    return get_transmittance_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu_s)
        * smoothstep(
            -sin_theta_h * atmosphere.sun_angular_radius,
            sin_theta_h * atmosphere.sun_angular_radius,
            mu_s - cos_theta_h,
        );
}

float rayleigh_phase_function(float nu) {
    let k = 3.0 / (16.0 * PI);
    return k * (1.0 + nu * nu);
}

float mie_phase_function(float g, float nu) {
    let k = 3.0 / (8.0 * PI) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + nu * nu) / pow(1.0 + g * g - 2.0 * g * nu, 1.5);
}

float4 get_scattering_texture_uvwz_from_r_mu_mu_s_nu(AtmosphereParameters atmosphere, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    
    let rho = safe_sqrt(r * r - atmosphere.bottom_radius * atmosphere.bottom_radius);
    let u_r = get_texture_coord_from_unit_range(rho / h, SCATTERING_TEXTURE_R_SIZE);

    
    let r_mu = r * mu;
    let discriminant = r_mu * r_mu - r * r + atmosphere.bottom_radius * atmosphere.bottom_radius;
    var u_mu: float = (float)0;
    if (ray_r_mu_intersects_ground) {
        
        let d = -r_mu - safe_sqrt(discriminant);
        let d_min = r - atmosphere.bottom_radius;
        let d_max = rho;
        let x = select(d_max == d_min, 0.0, (d - d_min) / (d_max - d_min));
        u_mu = 0.5 - 0.5 * get_texture_coord_from_unit_range(x, SCATTERING_TEXTURE_MU_SIZE / 2);
    } else {
        
        let d = -r_mu + safe_sqrt(discriminant + h * h);
        let d_min = atmosphere.top_radius - r;
        let d_max = rho + h;
        u_mu = 0.5 + 0.5 * get_texture_coord_from_unit_range((d - d_min) / (d_max - d_min), SCATTERING_TEXTURE_MU_SIZE / 2);
    }

    let d = distance_to_top_atmosphere_boundary(atmosphere, atmosphere.bottom_radius, mu_s);
    let d_min = atmosphere.top_radius - atmosphere.bottom_radius;
    let d_max = h;
    let a = (d - d_min) / (d_max - d_min);
    let big_d = distance_to_top_atmosphere_boundary(atmosphere, atmosphere.bottom_radius, atmosphere.mu_s_min);
    let big_a = (big_d - d_min) / (d_max - d_min);
    
    let u_mu_s = get_texture_coord_from_unit_range(max(1.0 - a / big_a, 0.0) / (1.0 + a), SCATTERING_TEXTURE_MU_S_SIZE);

    let u_nu = (nu + 1.0) / 2.0;
    return float4(u_nu, u_mu_s, u_mu, u_r);
}

float2 get_irradiance_texture_uv_from_r_mu_s(AtmosphereParameters atmosphere, float r, float mu_s) {
    let x_r = (r - atmosphere.bottom_radius) / (atmosphere.top_radius - atmosphere.bottom_radius);
    let x_mu_s = mu_s * 0.5 + 0.5;
    return float2(
        get_texture_coord_from_unit_range(x_mu_s, IRRADIANCE_TEXTURE_WIDTH),
        get_texture_coord_from_unit_range(x_r, IRRADIANCE_TEXTURE_HEIGHT),
    );
}

float3 get_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float r, float mu_s) {
    let uv = get_irradiance_texture_uv_from_r_mu_s(atmosphere, r, mu_s);
    return wp_sample_level(irradiance_texture, linear_sampler, uv, 0.0).rgb;
}


float4 get_scattering(AtmosphereParameters atmosphere, Texture3D<float4> scattering_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    let uvwz = get_scattering_texture_uvwz_from_r_mu_mu_s_nu(atmosphere, r, mu, mu_s, nu, ray_r_mu_intersects_ground);
    let tex_coord_x = uvwz.x * float(SCATTERING_TEXTURE_NU_SIZE - 1);
    let tex_x = floor(tex_coord_x);
    let lerp = tex_coord_x - tex_x;
    let uvw_a = float3((tex_x + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let uvw_b = float3((tex_x + 1.0 + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    return wp_sample_level(scattering_texture, linear_sampler, uvw_a, 0.0) * (1.0 - lerp)
        + wp_sample_level(scattering_texture, linear_sampler, uvw_b, 0.0) * lerp;
}



float get_layer_density(DensityProfileLayer layer, float altitude) {
    let density = layer.exp_term * exp(layer.exp_scale * altitude) + layer.linear_term * altitude + layer.constant_term;
    return clamp(density, 0.0, 1.0);
}

float get_profile_density(DensityProfile profile, float altitude_in) {
    
    
    let altitude = max(altitude_in, 0.0);
    if (altitude < profile.lower.width) {
        return get_layer_density(profile.lower, altitude);
    }
    return get_layer_density(profile.upper, altitude);
}

float compute_optical_length_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, DensityProfile profile, float r, float mu) {
    
    let sample_count = 500;
    let dx = distance_to_top_atmosphere_boundary(atmosphere, r, mu) / float(sample_count);
    var result = 0.0;
    for (var i = 0; i <= sample_count; i++) {
        let d_i = float(i) * dx;
        
        let r_i = sqrt(d_i * d_i + 2.0 * r * mu * d_i + r * r);
        let y_i = get_profile_density(profile, r_i - atmosphere.bottom_radius);
        let weight_i = select(i == 0 || i == sample_count, 0.5, 1.0);
        result += y_i * weight_i * dx;
    }
    return result;
}



float3 compute_optical_depth_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu) {
    return atmosphere.rayleigh_scattering
        * compute_optical_length_to_top_atmosphere_boundary(atmosphere, atmosphere.rayleigh_density, r, mu)
        + atmosphere.mie_extinction
        * compute_optical_length_to_top_atmosphere_boundary(atmosphere, atmosphere.mie_density, r, mu)
        + atmosphere.absorption_extinction
        * compute_optical_length_to_top_atmosphere_boundary(atmosphere, atmosphere.absorption_density, r, mu);
}

float get_unit_range_from_texture_coord(float u, int texture_size) {
    return (u - 0.5 / float(texture_size)) / (1.0 - 1.0 / float(texture_size));
}

struct RMu {
    float r;
    float mu;
};RMu get_r_mu_from_transmittance_texture_uv(AtmosphereParameters atmosphere, float2 uv) {
    let x_mu = get_unit_range_from_texture_coord(uv.x, TRANSMITTANCE_TEXTURE_WIDTH);
    let x_r = get_unit_range_from_texture_coord(uv.y, TRANSMITTANCE_TEXTURE_HEIGHT);
    
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    
    let rho = h * x_r;
    let r = sqrt(rho * rho + atmosphere.bottom_radius * atmosphere.bottom_radius);
    
    let d_min = atmosphere.top_radius - r;
    let d_max = rho + h;
    let d = d_min + x_mu * (d_max - d_min);
    var mu = select(d == 0.0, 1.0, (h * h - rho * rho - d * d) / (2.0 * r * d));
    mu = clamp_cosine(mu);
    return RMu(r, mu);
}

float3 compute_optical_depth_to_top_atmosphere_boundary_texture(AtmosphereParameters atmosphere, float2 frag_coord) {
    let size = float2(float(TRANSMITTANCE_TEXTURE_WIDTH), float(TRANSMITTANCE_TEXTURE_HEIGHT));
    let r_mu = get_r_mu_from_transmittance_texture_uv(atmosphere, frag_coord / size);
    return compute_optical_depth_to_top_atmosphere_boundary(atmosphere, r_mu.r, r_mu.mu);
}

struct RayleighMie {
    float3 rayleigh;
    float3 mie;
};RayleighMie compute_single_scattering_integrand(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu, float mu_s, float nu, float d, bool ray_r_mu_intersects_ground) {
    let r_d = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_s_d = clamp_cosine((r * mu_s + d * nu) / r_d);
    let transmittance = get_transmittance(atmosphere, transmittance_texture, r, mu, d, ray_r_mu_intersects_ground)
        * get_transmittance_to_sun(atmosphere, transmittance_texture, r_d, mu_s_d);
    return RayleighMie(
        transmittance * get_profile_density(atmosphere.rayleigh_density, r_d - atmosphere.bottom_radius),
        transmittance * get_profile_density(atmosphere.mie_density, r_d - atmosphere.bottom_radius),
    );
}

float distance_to_nearest_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu, bool ray_r_mu_intersects_ground) {
    if (ray_r_mu_intersects_ground) {
        return distance_to_bottom_atmosphere_boundary(atmosphere, r, mu);
    }
    return distance_to_top_atmosphere_boundary(atmosphere, r, mu);
}

RayleighMie compute_single_scattering(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    
    
    
    let sample_count = INTEGRATION_INTERVALS;
    let length = distance_to_nearest_atmosphere_boundary(atmosphere, r, mu, ray_r_mu_intersects_ground);
    var rayleigh_sum = float3(0.0);
    var mie_sum = float3(0.0);
    var previous = compute_single_scattering_integrand(
        atmosphere, transmittance_texture, r, mu, mu_s, nu, 0.0, ray_r_mu_intersects_ground,
    );
    var previous_d = 0.0;
    for (var i = 1; i <= sample_count; i++) {
        let t = float(i) / float(sample_count);
        let d_i = length * t * t;
        let wp_sample_value = compute_single_scattering_integrand(
            atmosphere, transmittance_texture, r, mu, mu_s, nu, d_i, ray_r_mu_intersects_ground,
        );
        let dx = d_i - previous_d;
        rayleigh_sum += (previous.rayleigh + wp_sample_value.rayleigh) * (0.5 * dx);
        mie_sum += (previous.mie + wp_sample_value.mie) * (0.5 * dx);
        previous = wp_sample_value;
        previous_d = d_i;
    }
    return RayleighMie(
        rayleigh_sum * atmosphere.solar_irradiance * atmosphere.rayleigh_scattering,
        mie_sum * atmosphere.solar_irradiance * atmosphere.mie_scattering,
    );
}


static const int INTEGRATION_INTERVALS = 96;

struct ScatteringCoordinates {
    float r;
    float mu;
    float mu_s;
    float nu;
    bool ray_r_mu_intersects_ground;
};ScatteringCoordinates get_r_mu_mu_s_nu_from_scattering_texture_uvwz(AtmosphereParameters atmosphere, float4 uvwz) {
    
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    
    let rho = h * get_unit_range_from_texture_coord(uvwz.w, SCATTERING_TEXTURE_R_SIZE);
    let r = sqrt(rho * rho + atmosphere.bottom_radius * atmosphere.bottom_radius);

    var mu: float = (float)0;
    var ray_r_mu_intersects_ground: bool = (bool)0;
    if (uvwz.z < 0.5) {
        
        let d_min = r - atmosphere.bottom_radius;
        let d_max = rho;
        let d = d_min + (d_max - d_min) * get_unit_range_from_texture_coord(1.0 - 2.0 * uvwz.z, SCATTERING_TEXTURE_MU_SIZE / 2);
        mu = select(d == 0.0, -1.0, clamp_cosine(-(rho * rho + d * d) / (2.0 * r * d)));
        ray_r_mu_intersects_ground = true;
    } else {
        
        let d_min = atmosphere.top_radius - r;
        let d_max = rho + h;
        let d = d_min + (d_max - d_min) * get_unit_range_from_texture_coord(2.0 * uvwz.z - 1.0, SCATTERING_TEXTURE_MU_SIZE / 2);
        mu = select(d == 0.0, 1.0, clamp_cosine((h * h - rho * rho - d * d) / (2.0 * r * d)));
        ray_r_mu_intersects_ground = false;
    }

    let x_mu_s = get_unit_range_from_texture_coord(uvwz.y, SCATTERING_TEXTURE_MU_S_SIZE);
    let d_min = atmosphere.top_radius - atmosphere.bottom_radius;
    let d_max = h;
    let big_d = distance_to_top_atmosphere_boundary(atmosphere, atmosphere.bottom_radius, atmosphere.mu_s_min);
    let big_a = (big_d - d_min) / (d_max - d_min);
    let a = (big_a - x_mu_s * big_a) / (1.0 + x_mu_s * big_a);
    let d = d_min + min(a, big_a) * (d_max - d_min);
    let mu_s = select(d == 0.0, 1.0, clamp_cosine((h * h - d * d) / (2.0 * atmosphere.bottom_radius * d)));

    let nu = clamp_cosine(uvwz.x * 2.0 - 1.0);
    return ScatteringCoordinates(r, mu, mu_s, nu, ray_r_mu_intersects_ground);
}

ScatteringCoordinates get_r_mu_mu_s_nu_from_scattering_texture_frag_coord(AtmosphereParameters atmosphere, float3 frag_coord) {
    let size = float4(
        float(SCATTERING_TEXTURE_NU_SIZE - 1),
        float(SCATTERING_TEXTURE_MU_S_SIZE),
        float(SCATTERING_TEXTURE_MU_SIZE),
        float(SCATTERING_TEXTURE_R_SIZE),
    );
    let frag_coord_nu = floor(frag_coord.x / float(SCATTERING_TEXTURE_MU_S_SIZE));
    let frag_coord_mu_s = frag_coord.x - float(SCATTERING_TEXTURE_MU_S_SIZE) * floor(frag_coord.x / float(SCATTERING_TEXTURE_MU_S_SIZE));
    let uvwz = float4(frag_coord_nu, frag_coord_mu_s, frag_coord.y, frag_coord.z) / size;
    var coordinates = get_r_mu_mu_s_nu_from_scattering_texture_uvwz(atmosphere, uvwz);
    
    let mu = coordinates.mu;
    let mu_s = coordinates.mu_s;
    coordinates.nu = clamp(
        coordinates.nu,
        mu * mu_s - sqrt((1.0 - mu * mu) * (1.0 - mu_s * mu_s)),
        mu * mu_s + sqrt((1.0 - mu * mu) * (1.0 - mu_s * mu_s)),
    );
    return coordinates;
}

RayleighMie compute_single_scattering_texture(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float3 frag_coord) {
    let c = get_r_mu_mu_s_nu_from_scattering_texture_frag_coord(atmosphere, frag_coord);
    return compute_single_scattering(atmosphere, transmittance_texture, c.r, c.mu, c.mu_s, c.nu, c.ray_r_mu_intersects_ground);
}



float3 get_scattering_of_order(AtmosphereParameters atmosphere, Texture3D<float4> single_rayleigh_scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> multiple_scattering_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground, int scattering_order) {
    if (scattering_order == 1) {
        let rayleigh = get_scattering(
            atmosphere, single_rayleigh_scattering_texture, linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground,
        ).rgb;
        let mie = get_scattering(
            atmosphere, single_mie_scattering_texture, linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground,
        ).rgb;
        return rayleigh * rayleigh_phase_function(nu) + mie * mie_phase_function(atmosphere.mie_phase_function_g, nu);
    }
    return get_scattering(
        atmosphere, multiple_scattering_texture, linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground,
    ).rgb;
}

float3 compute_scattering_density(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> single_rayleigh_scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> multiple_scattering_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, int scattering_order) {
    
    
    let zenith_direction = float3(0.0, 0.0, 1.0);
    let omega = float3(sqrt(1.0 - mu * mu), 0.0, mu);
    let sun_dir_x = select(omega.x == 0.0, 0.0, (nu - mu * mu_s) / omega.x);
    let sun_dir_y = sqrt(max(1.0 - sun_dir_x * sun_dir_x - mu_s * mu_s, 0.0));
    let omega_s = float3(sun_dir_x, sun_dir_y, mu_s);

    let sample_count = 16;
    let dphi = PI / float(sample_count);
    let dtheta = PI / float(sample_count);
    var rayleigh_mie = float3(0.0);

    let rayleigh_density = get_profile_density(atmosphere.rayleigh_density, r - atmosphere.bottom_radius);
    let mie_density = get_profile_density(atmosphere.mie_density, r - atmosphere.bottom_radius);

    
    for (var l = 0; l < sample_count; l++) {
        let theta = (float(l) + 0.5) * dtheta;
        let cos_theta = cos(theta);
        let sin_theta = sin(theta);
        let ray_r_theta_intersects_ground = ray_intersects_ground(atmosphere, r, cos_theta);

        
        var distance_to_ground = 0.0;
        var transmittance_to_ground = float3(0.0);
        var ground_albedo = float3(0.0);
        if (ray_r_theta_intersects_ground) {
            distance_to_ground = distance_to_bottom_atmosphere_boundary(atmosphere, r, cos_theta);
            transmittance_to_ground = get_transmittance(atmosphere, transmittance_texture, r, cos_theta, distance_to_ground, true);
            ground_albedo = atmosphere.ground_albedo;
        }

        for (var m = 0; m < 2 * sample_count; m++) {
            let phi = (float(m) + 0.5) * dphi;
            let omega_i = float3(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);
            let domega_i = dtheta * dphi * sin(theta);

            
            let nu_a = dot(omega_s, omega_i);
            var incident_radiance = get_scattering_of_order(
                atmosphere,
                single_rayleigh_scattering_texture,
                single_mie_scattering_texture,
                multiple_scattering_texture,
                linear_sampler,
                r,
                omega_i.z,
                mu_s,
                nu_a,
                ray_r_theta_intersects_ground,
                scattering_order - 1,
            );

            
            
            let ground_normal = normalize(zenith_direction * r + omega_i * distance_to_ground);
            let ground_irradiance = get_irradiance(
                atmosphere, irradiance_texture, linear_sampler, atmosphere.bottom_radius, dot(ground_normal, omega_s),
            );
            incident_radiance += transmittance_to_ground * ground_albedo * (1.0 / PI) * ground_irradiance;

            
            
            let nu_b = dot(omega, omega_i);
            rayleigh_mie += incident_radiance
                * (atmosphere.rayleigh_scattering * rayleigh_density * rayleigh_phase_function(nu_b)
                    + atmosphere.mie_scattering * mie_density * mie_phase_function(atmosphere.mie_phase_function_g, nu_b))
                * domega_i;
        }
    }
    return rayleigh_mie;
}

float3 compute_multiple_scattering(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> scattering_density_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    
    let sample_count = INTEGRATION_INTERVALS;
    let length = distance_to_nearest_atmosphere_boundary(atmosphere, r, mu, ray_r_mu_intersects_ground);
    var rayleigh_mie_sum = float3(0.0);
    var previous = float3(0.0);
    var previous_d = 0.0;
    for (var i = 0; i <= sample_count; i++) {
        let t = float(i) / float(sample_count);
        let d_i = length * t * t;
        
        let r_i = clamp_radius(atmosphere, sqrt(d_i * d_i + 2.0 * r * mu * d_i + r * r));
        let mu_i = clamp_cosine((r * mu + d_i) / r_i);
        let mu_s_i = clamp_cosine((r * mu_s + d_i * nu) / r_i);
        let rayleigh_mie_i = get_scattering(
            atmosphere, scattering_density_texture, linear_sampler, r_i, mu_i, mu_s_i, nu, ray_r_mu_intersects_ground,
        ).rgb
            * get_transmittance(atmosphere, transmittance_texture, r, mu, d_i, ray_r_mu_intersects_ground);
        if (i > 0) {
            rayleigh_mie_sum += (previous + rayleigh_mie_i) * (0.5 * (d_i - previous_d));
        }
        previous = rayleigh_mie_i;
        previous_d = d_i;
    }
    return rayleigh_mie_sum;
}

float3 compute_direct_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu_s) {
    let alpha_s = atmosphere.sun_angular_radius;
    
    var average_cosine_factor: float = (float)0;
    if (mu_s < -alpha_s) {
        average_cosine_factor = 0.0;
    } else if (mu_s > alpha_s) {
        average_cosine_factor = mu_s;
    } else {
        average_cosine_factor = (mu_s + alpha_s) * (mu_s + alpha_s) / (4.0 * alpha_s);
    }
    return atmosphere.solar_irradiance
        * get_transmittance_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu_s)
        * average_cosine_factor;
}

float3 compute_indirect_irradiance(AtmosphereParameters atmosphere, Texture3D<float4> single_rayleigh_scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> multiple_scattering_texture, SamplerState linear_sampler, float r, float mu_s, int scattering_order) {
    let sample_count = 32;
    let dphi = PI / float(sample_count);
    let dtheta = PI / float(sample_count);

    var result = float3(0.0);
    let omega_s = float3(sqrt(1.0 - mu_s * mu_s), 0.0, mu_s);
    for (var j = 0; j < sample_count / 2; j++) {
        let theta = (float(j) + 0.5) * dtheta;
        for (var i = 0; i < 2 * sample_count; i++) {
            let phi = (float(i) + 0.5) * dphi;
            let omega = float3(cos(phi) * sin(theta), sin(phi) * sin(theta), cos(theta));
            let domega = dtheta * dphi * sin(theta);
            let nu = dot(omega, omega_s);
            result += get_scattering_of_order(
                atmosphere,
                single_rayleigh_scattering_texture,
                single_mie_scattering_texture,
                multiple_scattering_texture,
                linear_sampler,
                r,
                omega.z,
                mu_s,
                nu,
                false,
                scattering_order,
            ) * omega.z * domega;
        }
    }
    return result;
}

struct RMuS {
    float r;
    float mu_s;
};RMuS get_r_mu_s_from_irradiance_texture_uv(AtmosphereParameters atmosphere, float2 uv) {
    let x_mu_s = get_unit_range_from_texture_coord(uv.x, IRRADIANCE_TEXTURE_WIDTH);
    let x_r = get_unit_range_from_texture_coord(uv.y, IRRADIANCE_TEXTURE_HEIGHT);
    return RMuS(
        atmosphere.bottom_radius + x_r * (atmosphere.top_radius - atmosphere.bottom_radius),
        clamp_cosine(2.0 * x_mu_s - 1.0),
    );
}

float2 irradiance_texture_size() {
    return float2(float(IRRADIANCE_TEXTURE_WIDTH), float(IRRADIANCE_TEXTURE_HEIGHT));
}

float3 compute_direct_irradiance_texture(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float2 frag_coord) {
    let c = get_r_mu_s_from_irradiance_texture_uv(atmosphere, frag_coord / irradiance_texture_size());
    return compute_direct_irradiance(atmosphere, transmittance_texture, c.r, c.mu_s);
}

float3 compute_indirect_irradiance_texture(AtmosphereParameters atmosphere, Texture3D<float4> single_rayleigh_scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> multiple_scattering_texture, SamplerState linear_sampler, float2 frag_coord, int scattering_order) {
    let c = get_r_mu_s_from_irradiance_texture_uv(atmosphere, frag_coord / irradiance_texture_size());
    return compute_indirect_irradiance(
        atmosphere,
        single_rayleigh_scattering_texture,
        single_mie_scattering_texture,
        multiple_scattering_texture,
        linear_sampler,
        c.r,
        c.mu_s,
        scattering_order,
    );
}







struct Scattered {
    float3 rayleigh;
    float3 multiple;
    float3 mie;
    float3 transmittance;
};float3 combine(AtmosphereParameters atmosphere, Scattered scattered, float nu) {
    return (scattered.rayleigh + scattered.multiple) * rayleigh_phase_function(nu)
        + scattered.mie * mie_phase_function(atmosphere.mie_phase_function_g, nu);
}

struct Combined {
    float3 scattering;
    float3 single_mie;
    float3 higher_order;
};Combined get_combined_scattering(AtmosphereParameters atmosphere, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    let uvwz = get_scattering_texture_uvwz_from_r_mu_mu_s_nu(atmosphere, r, mu, mu_s, nu, ray_r_mu_intersects_ground);
    let tex_coord_x = uvwz.x * float(SCATTERING_TEXTURE_NU_SIZE - 1);
    let tex_x = floor(tex_coord_x);
    let lerp = tex_coord_x - tex_x;
    let uvw_a = float3((tex_x + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let uvw_b = float3((tex_x + 1.0 + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let scattering = wp_sample_level(scattering_texture, linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + wp_sample_level(scattering_texture, linear_sampler, uvw_b, 0.0).rgb * lerp;
    let single_mie = wp_sample_level(single_mie_scattering_texture, linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + wp_sample_level(single_mie_scattering_texture, linear_sampler, uvw_b, 0.0).rgb * lerp;
    let higher_order = wp_sample_level(higher_order_scattering_texture, linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + wp_sample_level(higher_order_scattering_texture, linear_sampler, uvw_b, 0.0).rgb * lerp;
    return Combined(scattering, single_mie, higher_order);
}


Scattered get_sky_radiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float3 camera_in, float3 view_ray, float shadow_length, float3 sun_direction) {
    var camera = camera_in;
    
    var r = length(camera);
    var rmu = dot(camera, view_ray);
    
    let distance_to_top = -rmu - safe_sqrt(rmu * rmu - r * r + atmosphere.top_radius * atmosphere.top_radius);
    
    if (distance_to_top > 0.0) {
        camera = camera + view_ray * distance_to_top;
        r = atmosphere.top_radius;
        rmu += distance_to_top;
    } else if (r > atmosphere.top_radius) {
        
        return Scattered(float3(0.0), float3(0.0), float3(0.0), float3(1.0));
    }
    let mu = rmu / r;
    let mu_s = dot(camera, sun_direction) / r;
    let nu = dot(view_ray, sun_direction);
    let ray_r_mu_intersects_ground = ray_intersects_ground(atmosphere, r, mu);

    let transmittance = select(ray_r_mu_intersects_ground, float3(0.0), get_transmittance_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu));
    if (shadow_length == 0.0) {
        let c = get_combined_scattering(
            atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
            linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground,
        );
        return Scattered(max(c.scattering - c.higher_order, float3(0.0)), c.higher_order, c.single_mie, transmittance);
    }
    
    
    let d = shadow_length;
    let r_p = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_p = (r * mu + d) / r_p;
    let mu_s_p = (r * mu_s + d * nu) / r_p;
    let c = get_combined_scattering(
        atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
        linear_sampler, r_p, mu_p, mu_s_p, nu, ray_r_mu_intersects_ground,
    );
    let shadow_transmittance = get_transmittance(
        atmosphere, transmittance_texture, r, mu, shadow_length, ray_r_mu_intersects_ground,
    );
    let single = max(c.scattering - c.higher_order, float3(0.0));
    return Scattered(single * shadow_transmittance, c.higher_order, c.single_mie * shadow_transmittance, transmittance);
}


float3 closest_point_on_ray(float3 camera, float3 wp_point) {
    let ray = wp_point - camera;
    let t = clamp(-dot(camera, ray) / dot(ray, ray), 0.0, 1.0);
    return camera + t * ray;
}

float2 ray_sphere_intersections(float3 camera, float3 direction, float radius) {
    let b = 2.0 * dot(direction, camera);
    let c = dot(camera, camera) - radius * radius;
    let discriminant = b * b - 4.0 * c;
    let q = sqrt(discriminant);
    return float2(-b - q, -b + q) * 0.5;
}

struct Clipped {
    float3 camera;
    float3 wp_point;
    bool below;
};Clipped clip_at_bottom_atmosphere(AtmosphereParameters atmosphere, float3 view_ray, float3 camera, float3 wp_point) {
    let bottom_radius = atmosphere.bottom_radius;
    let camera_below = length(camera) < bottom_radius;
    let point_below = length(wp_point) < bottom_radius;
    let t = ray_sphere_intersections(camera, view_ray, bottom_radius);
    let intersection = camera + view_ray * select(camera_below, t.y, t.x);
    return Clipped(
        select(camera_below, intersection, camera),
        select(point_below, intersection, wp_point),
        camera_below && point_below,
    );
}


Scattered get_sky_radiance_to_point(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float3 camera_in, float3 point_in, float shadow_length, float3 sun_direction) {
    let none = Scattered(float3(0.0), float3(0.0), float3(0.0), float3(1.0));
    
    if (length(closest_point_on_ray(camera_in, point_in)) > atmosphere.top_radius) {
        return none;
    }
    let view_ray = normalize(point_in - camera_in);
    let clipped = clip_at_bottom_atmosphere(atmosphere, view_ray, camera_in, point_in);
    if (clipped.below) {
        return none;
    }
    var camera = clipped.camera;
    let wp_point = clipped.wp_point;

    
    var r = length(camera);
    var rmu = dot(camera, view_ray);
    let distance_to_top = -rmu - safe_sqrt(rmu * rmu - r * r + atmosphere.top_radius * atmosphere.top_radius);
    if (distance_to_top > 0.0) {
        camera = camera + view_ray * distance_to_top;
        r = atmosphere.top_radius;
        rmu += distance_to_top;
    }

    
    var mu = rmu / r;
    let mu_s = dot(camera, sun_direction) / r;
    let nu = dot(view_ray, sun_direction);
    var d = length(wp_point - camera);
    let ray_r_mu_intersects_ground = ray_intersects_ground(atmosphere, r, mu);

    
    
    if (!ray_r_mu_intersects_ground) {
        let mu_horizon = -safe_sqrt(1.0 - (atmosphere.bottom_radius * atmosphere.bottom_radius) / (r * r));
        mu = max(mu, mu_horizon + 0.004);
    }

    let transmittance = get_transmittance(atmosphere, transmittance_texture, r, mu, d, ray_r_mu_intersects_ground);
    let c = get_combined_scattering(
        atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
        linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground,
    );

    
    
    d = max(d - shadow_length, 0.0);
    let r_p = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_p = (r * mu + d) / r_p;
    let mu_s_p = (r * mu_s + d * nu) / r_p;
    let c_p = get_combined_scattering(
        atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
        linear_sampler, r_p, mu_p, mu_s_p, nu, ray_r_mu_intersects_ground,
    );

    
    var shadow_transmittance = transmittance;
    if (shadow_length > 0.0) {
        
        shadow_transmittance = get_transmittance(atmosphere, transmittance_texture, r, mu, d, ray_r_mu_intersects_ground);
    }
    
    let single = max(c.scattering - c.higher_order, float3(0.0));
    let single_p = max(c_p.scattering - c_p.higher_order, float3(0.0));
    var single_mie = c.single_mie - shadow_transmittance * c_p.single_mie;
    
    single_mie = single_mie * smoothstep(0.0, 0.01, mu_s);
    return Scattered(
        single - shadow_transmittance * single_p,
        c.higher_order - transmittance * c_p.higher_order,
        single_mie,
        transmittance,
    );
}

struct SunAndSky {
    float3 sun;
    float3 skylight;
};SunAndSky get_sun_and_sky_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float3 wp_point, float3 normal, float3 sun_direction) {
    let r = length(wp_point);
    let mu_s = dot(wp_point, sun_direction) / r;
    let sky = get_irradiance(atmosphere, irradiance_texture, linear_sampler, r, mu_s) * (1.0 + dot(normal, wp_point) / r) * 0.5;
    let sun = atmosphere.solar_irradiance
        * get_transmittance_to_sun(atmosphere, transmittance_texture, r, mu_s)
        * max(dot(normal, sun_direction), 0.0);
    return SunAndSky(sun, sky);
}



SunAndSky get_sun_and_sky_scalar_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float3 wp_point, float3 sun_direction) {
    let r = length(wp_point);
    let mu_s = dot(wp_point, sun_direction) / r;
    let sky = get_irradiance(atmosphere, irradiance_texture, linear_sampler, r, mu_s) * 2.0 * PI;
    let sun = atmosphere.solar_irradiance * get_transmittance_to_sun(atmosphere, transmittance_texture, r, mu_s);
    return SunAndSky(sun, sky);
}


