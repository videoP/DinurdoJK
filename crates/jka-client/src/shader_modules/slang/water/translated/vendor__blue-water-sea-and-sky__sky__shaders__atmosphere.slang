// WP04 translated source fragment: vendor/blue-water-sea-and-sky/sky/shaders/atmosphere.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.






static const float BOTTOM_RADIUS_KM = 6360.0;
static const float TOP_RADIUS_KM = 6460.0;

static const float SEA_HEIGHT = 0.002;

static const float HORIZON_EDGE = 0.0047;

static const float HORIZON_HOLD = 0.002;

static const float SEA_ALBEDO = 0.06;


static const float GRADE_KNEE = 0.45;
static const float GRADE_CEILING = 0.95;
static const float3 GRADE_FLOOR = float3(0.006, 0.0105, 0.02);
static const float GRADE_FLOOR_HORIZON = 0.5;


struct SunSky {
    float3 sun;
    float3 skylight;
};struct SkyLight {
    float3 radiance;
    float3 transmittance;
};float3 planet_km(float3 position) {
    let camera = sky.camera_position;
    return float3(
        (position.x - camera.x) / 1000.0,
        position.y / 1000.0 + air.bottom_radius,
        (position.z - camera.z) / 1000.0,
    );
}



float3 camera_km() {
    return float3(0.0, air.bottom_radius + max(sky.camera_height, SEA_HEIGHT), 0.0);
}

float3 sea_km() {
    return float3(0.0, air.bottom_radius + SEA_HEIGHT, 0.0);
}



float aerosol_phase(float nu) {
    let lobe = sky.phase_lobe;
    let core = sky.phase_core;
    let x = rsqrt(max(lobe.y - lobe.z * nu, 1e-4));
    let y = rsqrt(max(core.y - core.z * nu, 1e-4));
    return lobe.x * (nu * nu + 1.0) * (x * x * x) + core.x * (y * y * y);
}





static const float3 SUN_TINT = float3(0.8544714731, 0.9810456685, 1.0178296435);



float3 lit(Scattered s, float nu) {
    return (s.rayleigh + s.multiple * (sky.multiple * SUN_TINT)) * rayleigh_phase_function(nu)
        + s.mie * aerosol_phase(nu) * SUN_TINT;
}


float3 shoulder(float3 exposed) {
    let brightness = max(luminance(exposed), 1e-6);
    let over = max(brightness - GRADE_KNEE, 0.0);
    let rolled = select(brightness > GRADE_KNEE, over / (over / (GRADE_CEILING - GRADE_KNEE) + 1.0) + GRADE_KNEE, brightness);
    return max(lerp(float3(brightness), exposed, sky.saturation), float3(0.0)) * (rolled / brightness);
}


float3 night_floor(float y) {
    let below = 1.0 - abs(y);
    let squared = below * below;
    return GRADE_FLOOR * (squared * squared * GRADE_FLOOR_HORIZON + 1.0) * sky.haze.z;
}


float3 grade(float3 exposed, float3 direction) {
    return shoulder(exposed) + night_floor(direction.y);
}




float3 scattered_along(float3 origin, float3 direction, float3 phase_direction, float shadow_length) {
    var light = float3(0.0);
    if (sky.sun_active > 0.5) {
        let s = get_sky_radiance(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            origin, direction, shadow_length, sky.sun_direction,
        );
        light += lit(s, dot(phase_direction, sky.sun_direction)) * sky.sun_scale;
    }
    if (sky.moon_active > 0.5) {
        let s = get_sky_radiance(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            origin, direction, 0.0, sky.moon_direction,
        );
        light += lit(s, dot(phase_direction, sky.moon_direction)) * sky.moon_scale;
    }
    return light;
}


float horizon_cosine(float r) {
    let ratio = air.bottom_radius / r;
    return -sqrt(max(1.0 - ratio * ratio, 0.0));
}


float3 held(float3 direction, float r) {
    let lowest = horizon_cosine(r) + HORIZON_HOLD;
    if (direction.y >= lowest) {
        return direction;
    }
    let across = direction.xz * rsqrt(max(dot(direction.xz, direction.xz), 1e-12));
    return float3(across.x * sqrt(1.0 - lowest * lowest), lowest, across.y * sqrt(1.0 - lowest * lowest));
}






SunSky sun_sky_scalar_irradiance(float3 point_km) {
    let s = get_sun_and_sky_scalar_irradiance(
        air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.sun_direction,
    );
    return SunSky(s.sun * sky.direct_scale, s.skylight * sky.diffuse_scale + GRADE_FLOOR * sky.haze.z * (2.0 * PI));
}


SunSky sun_sky_irradiance(float3 point_km, float3 normal) {
    let s = get_sun_and_sky_irradiance(
        air, transmittance_table, irradiance_table, linear_clamp, point_km, normal, sky.sun_direction,
    );
    let up = dot(normal, normalize(point_km)) * 0.5 + 0.5;
    return SunSky(s.sun * sky.direct_scale, s.skylight * sky.diffuse_scale + GRADE_FLOOR * sky.haze.z * (PI * up));
}




SkyLight sky_radiance_to_point(float3 camera, float3 wp_point, float shadow_length_km) {
    let direction = normalize(wp_point - camera);
    var light = float3(0.0);
    var transmittance = float3(1.0);
    if (sky.sun_active > 0.5) {
        let s = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, wp_point, shadow_length_km, sky.sun_direction,
        );
        light += lit(s, dot(direction, sky.sun_direction)) * sky.sun_scale;
        transmittance = s.transmittance;
    }
    if (sky.moon_active > 0.5) {
        let s = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, wp_point, 0.0, sky.moon_direction,
        );
        light += lit(s, dot(direction, sky.moon_direction)) * sky.moon_scale;
        transmittance = s.transmittance;
    }
    if (sky.sun_active <= 0.5 && sky.moon_active <= 0.5) {
        transmittance = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, wp_point, 0.0, sky.sun_direction,
        ).transmittance;
    }
    let opacity = 1.0 - clamp(luminance(transmittance), 0.0, 1.0);
    return SkyLight(shoulder(light) + night_floor(direction.y) * opacity, transmittance);
}



SkyLight sky_radiance_along(float3 camera, float3 direction, float shadow_length_km) {
    let r = length(camera);
    let mu = dot(camera, direction) / r;
    let ground = ray_intersects_ground(air, r, mu);
    let transmittance = select(ground, float3(0.0), get_transmittance_to_top_atmosphere_boundary(air, transmittance_table, min(r, air.top_radius), mu));
    let up = camera / r;
    let local = float3(direction.x, dot(direction, up), direction.z);
    return SkyLight(grade(scattered_along(camera, direction, direction, shadow_length_km), local), transmittance);
}





float3 dome_sky(float3 direction, bool from_sea, float shadow_length) {
    let origin = select(from_sea, sea_km(), camera_km());
    let along = held(direction, origin.y);
    
    
    return shoulder(scattered_along(origin, along, direction, shadow_length)) + night_floor(direction.y);
}



float3 sky_radiance(float3 direction, bool from_sea) {
    return dome_sky(direction, from_sea, 0.0);
}



float3 overcast(float3 sky_color) {
    return lerp(sky_color, float3(luminance(sky_color)), sky.haze.x) * sky.haze.y;
}



float3 fog_radiance(float3 direction) {
    return overcast(sky_radiance(direction, false));
}


float3 transmittance_to_space(float3 direction, bool from_sea) {
    let origin = select(from_sea, sea_km(), camera_km());
    let r = origin.y;
    let mu = direction.y;
    let horizon = horizon_cosine(r);
    let above = float3(direction.x, max(mu, horizon + HORIZON_EDGE), direction.z);
    return get_transmittance_to_top_atmosphere_boundary(air, transmittance_table, r, above.y)
        * smoothstep(horizon - HORIZON_EDGE, horizon + HORIZON_EDGE, mu);
}


float3 sun_transmittance(float3 position) {
    let wp_point = planet_km(position);
    let r = max(length(wp_point), air.bottom_radius);
    return get_transmittance_to_sun(air, transmittance_table, r, dot(wp_point, sky.sun_direction) / length(wp_point)) * sky.sun_lift;
}

float3 moon_transmittance(float3 position) {
    let wp_point = planet_km(position);
    let r = max(length(wp_point), air.bottom_radius);
    return get_transmittance_to_sun(air, transmittance_table, r, dot(wp_point, sky.moon_direction) / length(wp_point));
}

struct Aerial {
    float3 inscatter;
    float3 transmittance;
};Aerial aerial(float3 direction, float distance, bool from_sea) {
    let origin = select(from_sea, sea_km(), camera_km());
    let light = sky_radiance_to_point(origin, origin + direction * max(distance / 1000.0, 1e-4), 0.0);
    return Aerial(light.radiance, light.transmittance);
}

struct Ambient {
    float3 above;
    float3 below;
};Ambient ambient(float altitude) {
    let r = air.bottom_radius + max(altitude / 1000.0, SEA_HEIGHT);
    let wp_point = float3(0.0, r, 0.0);
    let up = float3(0.0, 1.0, 0.0);
    var above = float3(0.0);
    var sea = float3(0.0);
    let at_sea = float3(0.0, air.bottom_radius + SEA_HEIGHT, 0.0);
    if (sky.sun_active > 0.5) {
        let here = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, wp_point, up, sky.sun_direction);
        above += here.skylight * sky.diffuse_scale;
        let low = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, at_sea, up, sky.sun_direction);
        sea += low.sun * sky.direct_scale + low.skylight * sky.diffuse_scale;
    }
    if (sky.moon_active > 0.5) {
        
        let here = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, wp_point, up, sky.moon_direction);
        let low = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, at_sea, up, sky.moon_direction);
        above += here.skylight * sky.moon_scale;
        sea += (low.sun + low.skylight) * sky.moon_scale;
    }
    let down = get_transmittance_to_top_atmosphere_boundary(air, transmittance_table, r, 0.0);
    return Ambient(
        above / PI + GRADE_FLOOR * sky.haze.z,
        sea * (SEA_ALBEDO / PI) * lerp(float3(1.0), down, 0.5) + GRADE_FLOOR * sky.haze.z * 0.5,
    );
}


