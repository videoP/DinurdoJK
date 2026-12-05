// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: vendor/blue-water-sea-and-sky/sky/shaders/bruneton.wgsl + precompute.wgsl (all LUT stages)
// Precomputed atmospheric scattering: Eric Bruneton's model (2017, after Bruneton and Neyret 2008) as takram's
// three-geospatial atmosphere package ships it (`packages/atmosphere/src/shaders/bruneton/{definitions, common,
// precompute, runtime}.glsl`, three-geospatial at b012ad06), ported to WGSL. takram's changes are kept: transmittance
// read through a manual bilinear filter (its TRANSMITTANCE_PRECISION_LOG path, here over float32 texels that no
// SamplerState filters), a separate single-Mie table, a higher-order scattering table so light shafts occlude only single
// scattering, SafeSqrt toward the top of the air, rays clipped at the bottom of the air, the closest-point test and
// the horizon epsilon of GetSkyRadianceToPoint, and the guard on the Mie extrapolation. Every function takes the
// tables (and the SamplerState for the filtered ones) as arguments, so the precompute passes and the runtime
// (`naval_sky::atmosphere`, over the sky's group 1) share them. Lengths are kilometres, as takram's
// METER_TO_LENGTH_UNIT makes them; the RGB channels stand for 680, 550 and 440 nm. See THIRD_PARTY.md.
//
// Copyright (c) 2017 Eric Bruneton
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions
// are met:
// 1. Redistributions of source code must retain the above copyright
//    notice, this list of conditions and the following disclaimer.
// 2. Redistributions in binary form must reproduce the above copyright
//    notice, this list of conditions and the following disclaimer in the
//    documentation and/or other materials provided with the distribution.
// 3. Neither the name of the copyright holders nor the names of its
//    contributors may be used to endorse or promote products derived from
//    this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
// LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
// CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
// CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF
// THE POSSIBILITY OF SUCH DAMAGE.
//
// Precomputed Atmospheric Scattering
// Copyright (c) 2008 INRIA
// All rights reserved.
// (Redistributed under the same three conditions and disclaimer as above.)
//
// takram's changes: Copyright (c) 2024 Shota Matsuda, MIT License.
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NON-INFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.


static const float PI = 3.14159265358979323846;

// Table sizes (takram's constants.ts).
static const int TRANSMITTANCE_TEXTURE_WIDTH = 256;
static const int TRANSMITTANCE_TEXTURE_HEIGHT = 64;
static const int SCATTERING_TEXTURE_R_SIZE = 32;
static const int SCATTERING_TEXTURE_MU_SIZE = 128;
static const int SCATTERING_TEXTURE_MU_S_SIZE = 32;
static const int SCATTERING_TEXTURE_NU_SIZE = 8;
static const int IRRADIANCE_TEXTURE_WIDTH = 64;
static const int IRRADIANCE_TEXTURE_HEIGHT = 16;

// One layer of a density profile: exp_term * exp(exp_scale * h) + linear_term * h + constant_term, clamped to
// [0, 1], below `width` km (the upper layer runs to the top of the air). Padded to 32 bytes for uniform buffers.
struct DensityProfileLayer {
    float width;
    float exp_term;
    float exp_scale;
    float linear_term;
    float constant_term;
    float padding_a;
    float padding_b;
    float padding_c;

};

struct DensityProfile {
    DensityProfileLayer lower;
    DensityProfileLayer upper;

};// `AtmosphereParameters` (definitions.glsl), laid result_out for a uniform buffer (`naval_sky::model::AtmosphereParameters`
// on the Rust side): every vec3 at a 16-byte offset, the profiles at 16-byte offsets.
struct AtmosphereParameters {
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

};// --- common.glsl ---------------------------------------------------------------------------------------------

float clamp_cosine(float mu) {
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
    // Distance to the top of the air for a horizontal ray at ground level.
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    // Distance to the horizon.
    let rho = safe_sqrt(r * r - atmosphere.bottom_radius * atmosphere.bottom_radius);
    // Distance to the top of the air for the ray (r, mu), and its extremes over all mu.
    let d = distance_to_top_atmosphere_boundary(atmosphere, r, mu);
    let d_min = atmosphere.top_radius - r;
    let d_max = rho + h;
    let x_mu = (d - d_min) / (d_max - d_min);
    let x_r = rho / h;
    return float2(
        get_texture_coord_from_unit_range(x_mu, TRANSMITTANCE_TEXTURE_WIDTH),
        get_texture_coord_from_unit_range(x_r, TRANSMITTANCE_TEXTURE_HEIGHT));
}

float3 transmittance_texel(Texture2D<float4> transmittance_texture, int2 coord) {
    let top = int2(TRANSMITTANCE_TEXTURE_WIDTH - 1, TRANSMITTANCE_TEXTURE_HEIGHT - 1);
    return transmittance_texture.Load(int3(clamp(coord, int2(0), top), 0)).rgb;
}

// The transmittance table holds float32 optical depth (takram's TRANSMITTANCE_PRECISION_LOG idea, which keeps
// tiny transmittance from underflowing), which no WebGPU SamplerState need filter: filtered here by hand, clamped to the
// edge.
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

// Bruneton's ratio of two transmittances to the top of the air, taken as a difference of optical depths so that
// long paths through a hazy map's air (optical depth past float32's exp range) neither underflow nor divide 0 by 0.
float3 get_transmittance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu, float d, bool ray_r_mu_intersects_ground) {
    let r_d = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_d = clamp_cosine((r * mu + d) / r_d);
    if (ray_r_mu_intersects_ground) {
        return exp(-max(
            get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r_d, -mu_d)
                - get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, -mu),
            float3(0.0)));
    }
    return exp(-max(
        get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu)
            - get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r_d, mu_d),
        float3(0.0)));
}

float3 get_transmittance_to_sun(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu_s) {
    let sin_theta_h = atmosphere.bottom_radius / r;
    let cos_theta_h = -sqrt(max(1.0 - sin_theta_h * sin_theta_h, 0.0));
    return get_transmittance_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu_s)
        * smoothstep(
            -sin_theta_h * atmosphere.sun_angular_radius,
            sin_theta_h * atmosphere.sun_angular_radius,
            mu_s - cos_theta_h);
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
    // Distance to the top of the air for a horizontal ray at ground level.
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    // Distance to the horizon.
    let rho = safe_sqrt(r * r - atmosphere.bottom_radius * atmosphere.bottom_radius);
    let u_r = get_texture_coord_from_unit_range(rho / h, SCATTERING_TEXTURE_R_SIZE);

    // Discriminant of the ray (r, mu) meeting the ground.
    let r_mu = r * mu;
    let discriminant = r_mu * r_mu - r * r + atmosphere.bottom_radius * atmosphere.bottom_radius;
    float u_mu;
    if (ray_r_mu_intersects_ground) {
        // Distance to the ground for the ray (r, mu), and its extremes over all mu.
        let d = -r_mu - safe_sqrt(discriminant);
        let d_min = r - atmosphere.bottom_radius;
        let d_max = rho;
        let x = select(d_max == d_min, 0.0, (d - d_min) / (d_max - d_min));
        u_mu = 0.5 - 0.5 * get_texture_coord_from_unit_range(x, SCATTERING_TEXTURE_MU_SIZE / 2);
    } else {
        // Distance to the top of the air for the ray (r, mu), and its extremes over all mu.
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
    // An ad-hoc function equal to 0 for mu_s = mu_s_min, 1 for mu_s = 1, with a large slope around mu_s = 0.
    let u_mu_s = get_texture_coord_from_unit_range(max(1.0 - a / big_a, 0.0) / (1.0 + a), SCATTERING_TEXTURE_MU_S_SIZE);

    let u_nu = (nu + 1.0) / 2.0;
    return float4(u_nu, u_mu_s, u_mu, u_r);
}

float2 get_irradiance_texture_uv_from_r_mu_s(AtmosphereParameters atmosphere, float r, float mu_s) {
    let x_r = (r - atmosphere.bottom_radius) / (atmosphere.top_radius - atmosphere.bottom_radius);
    let x_mu_s = mu_s * 0.5 + 0.5;
    return float2(
        get_texture_coord_from_unit_range(x_mu_s, IRRADIANCE_TEXTURE_WIDTH),
        get_texture_coord_from_unit_range(x_r, IRRADIANCE_TEXTURE_HEIGHT));
}

float3 get_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float r, float mu_s) {
    let uv = get_irradiance_texture_uv_from_r_mu_s(atmosphere, r, mu_s);
    return irradiance_texture.SampleLevel(linear_sampler, uv, 0.0).rgb;
}

// A 4D scattering table read as two trilinear reads along nu (`GetScattering`, the AbstractScatteringTexture form).
float4 get_scattering(AtmosphereParameters atmosphere, Texture3D<float4> scattering_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    let uvwz = get_scattering_texture_uvwz_from_r_mu_mu_s_nu(atmosphere, r, mu, mu_s, nu, ray_r_mu_intersects_ground);
    let tex_coord_x = uvwz.x * float(SCATTERING_TEXTURE_NU_SIZE - 1);
    let tex_x = floor(tex_coord_x);
    let blend_fraction = tex_coord_x - tex_x;
    let uvw_a = float3((tex_x + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let uvw_b = float3((tex_x + 1.0 + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    return scattering_texture.SampleLevel(linear_sampler, uvw_a, 0.0) * (1.0 - blend_fraction)
        + scattering_texture.SampleLevel(linear_sampler, uvw_b, 0.0) * blend_fraction;
}

// --- precompute.glsl ------------------------------------------------------------------------------------------

float get_layer_density(DensityProfileLayer layer, float altitude) {
    let density = layer.exp_term * exp(layer.exp_scale * altitude) + layer.linear_term * altitude + layer.constant_term;
    return clamp(density, 0.0, 1.0);
}

float get_profile_density(DensityProfile profile, float altitude_in) {
    // A sample at the bottom of the air can round a hair below it in float32, which would pick the lower layer
    // (all zero for the molecules and the aerosol) and lose the densest sample of a sea-level ray: held at 0.
    let altitude = max(altitude_in, 0.0);
    if (altitude < profile.lower.width) {
        return get_layer_density(profile.lower, altitude);
    }
    return get_layer_density(profile.upper, altitude);
}

float compute_optical_length_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, DensityProfile profile, float r, float mu) {
    // Number of intervals of the numerical integration (trapezoidal rule).
    let sample_count = 500;
    let dx = distance_to_top_atmosphere_boundary(atmosphere, r, mu) / float(sample_count);
    var result = 0.0;
    for (var i = 0; i <= sample_count; i++) {
        let d_i = float(i) * dx;
        // Distance between the sample and the planet's centre.
        let r_i = sqrt(d_i * d_i + 2.0 * r * mu * d_i + r * r);
        let y_i = get_profile_density(profile, r_i - atmosphere.bottom_radius);
        let weight_i = select(i == 0 || i == sample_count, 0.5, 1.0);
        result += y_i * weight_i * dx;
    }
    return result;
}

// The optical depth to the top of the air (the table stores it rather than its exponential; see
// `get_optical_depth_to_top_atmosphere_boundary`).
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

};
RMu make_RMu(float a0, float a1) { RMu r; r.r = a0; r.mu = a1; return r; }
RMu get_r_mu_from_transmittance_texture_uv(AtmosphereParameters atmosphere, float2 uv) {
    let x_mu = get_unit_range_from_texture_coord(uv.x, TRANSMITTANCE_TEXTURE_WIDTH);
    let x_r = get_unit_range_from_texture_coord(uv.y, TRANSMITTANCE_TEXTURE_HEIGHT);
    // Distance to the top of the air for a horizontal ray at ground level.
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    // Distance to the horizon, from which r follows.
    let rho = h * x_r;
    let r = sqrt(rho * rho + atmosphere.bottom_radius * atmosphere.bottom_radius);
    // Distance to the top of the air for the ray (r, mu) and its extremes, from which mu follows.
    let d_min = atmosphere.top_radius - r;
    let d_max = rho + h;
    let d = d_min + x_mu * (d_max - d_min);
    var mu = select(d == 0.0, 1.0, (h * h - rho * rho - d * d) / (2.0 * r * d));
    mu = clamp_cosine(mu);
    return make_RMu(r, mu);
}

float3 compute_optical_depth_to_top_atmosphere_boundary_texture(AtmosphereParameters atmosphere, float2 frag_coord) {
    let size = float2(float(TRANSMITTANCE_TEXTURE_WIDTH), float(TRANSMITTANCE_TEXTURE_HEIGHT));
    let r_mu = get_r_mu_from_transmittance_texture_uv(atmosphere, frag_coord / size);
    return compute_optical_depth_to_top_atmosphere_boundary(atmosphere, r_mu.r, r_mu.mu);
}

struct RayleighMie {
    float3 rayleigh;
    float3 mie;

};
RayleighMie make_RayleighMie(float3 a0, float3 a1) { RayleighMie r; r.rayleigh = a0; r.mie = a1; return r; }
RayleighMie compute_single_scattering_integrand(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu, float mu_s, float nu, float d, bool ray_r_mu_intersects_ground) {
    let r_d = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_s_d = clamp_cosine((r * mu_s + d * nu) / r_d);
    let transmittance = get_transmittance(atmosphere, transmittance_texture, r, mu, d, ray_r_mu_intersects_ground)
        * get_transmittance_to_sun(atmosphere, transmittance_texture, r_d, mu_s_d);
    return make_RayleighMie(
        transmittance * get_profile_density(atmosphere.rayleigh_density, r_d - atmosphere.bottom_radius),
        transmittance * get_profile_density(atmosphere.mie_density, r_d - atmosphere.bottom_radius));
}

float distance_to_nearest_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu, bool ray_r_mu_intersects_ground) {
    if (ray_r_mu_intersects_ground) {
        return distance_to_bottom_atmosphere_boundary(atmosphere, r, mu);
    }
    return distance_to_top_atmosphere_boundary(atmosphere, r, mu);
}

RayleighMie compute_single_scattering(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    // The trapezoidal rule over `sample_count` intervals that grow quadratically from the viewpoint (Bruneton's are
    // 50 equal ones): along a horizon ray a hazy map's air is opaque within a few kilometres of a path hundreds
    // long, which equal intervals of 15-20 km overstate several times; takram's thin default air agrees either way.
    let sample_count = INTEGRATION_INTERVALS;
    let length = distance_to_nearest_atmosphere_boundary(atmosphere, r, mu, ray_r_mu_intersects_ground);
    var rayleigh_sum = float3(0.0);
    var mie_sum = float3(0.0);
    var previous = compute_single_scattering_integrand(
        atmosphere, transmittance_texture, r, mu, mu_s, nu, 0.0, ray_r_mu_intersects_ground);
    var previous_d = 0.0;
    for (var i = 1; i <= sample_count; i++) {
        let t = float(i) / float(sample_count);
        let d_i = length * t * t;
        let sample = compute_single_scattering_integrand(
            atmosphere, transmittance_texture, r, mu, mu_s, nu, d_i, ray_r_mu_intersects_ground);
        let dx = d_i - previous_d;
        rayleigh_sum += (previous.rayleigh + sample.rayleigh) * (0.5 * dx);
        mie_sum += (previous.mie + sample.mie) * (0.5 * dx);
        previous = sample;
        previous_d = d_i;
    }
    return make_RayleighMie(
        rayleigh_sum * atmosphere.solar_irradiance * atmosphere.rayleigh_scattering,
        mie_sum * atmosphere.solar_irradiance * atmosphere.mie_scattering);
}

// Intervals of the single- and multiple-scattering integrals (Bruneton: 50 equal ones).
static const int INTEGRATION_INTERVALS = 96;

struct ScatteringCoordinates {
    float r;
    float mu;
    float mu_s;
    float nu;
    bool ray_r_mu_intersects_ground;

};
ScatteringCoordinates make_ScatteringCoordinates(float a0, float a1, float a2, float a3, bool a4) { ScatteringCoordinates r; r.r = a0; r.mu = a1; r.mu_s = a2; r.nu = a3; r.ray_r_mu_intersects_ground = a4; return r; }
ScatteringCoordinates get_r_mu_mu_s_nu_from_scattering_texture_uvwz(AtmosphereParameters atmosphere, float4 uvwz) {
    // Distance to the top of the air for a horizontal ray at ground level.
    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);
    // Distance to the horizon.
    let rho = h * get_unit_range_from_texture_coord(uvwz.w, SCATTERING_TEXTURE_R_SIZE);
    let r = sqrt(rho * rho + atmosphere.bottom_radius * atmosphere.bottom_radius);

    float mu;
    bool ray_r_mu_intersects_ground;
    if (uvwz.z < 0.5) {
        // Distance to the ground for the ray (r, mu) and its extremes over all mu, from which mu follows.
        let d_min = r - atmosphere.bottom_radius;
        let d_max = rho;
        let d = d_min + (d_max - d_min) * get_unit_range_from_texture_coord(1.0 - 2.0 * uvwz.z, SCATTERING_TEXTURE_MU_SIZE / 2);
        mu = select(d == 0.0, -1.0, clamp_cosine(-(rho * rho + d * d) / (2.0 * r * d)));
        ray_r_mu_intersects_ground = true;
    } else {
        // Distance to the top of the air for the ray (r, mu) and its extremes over all mu, from which mu follows.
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
    return make_ScatteringCoordinates(r, mu, mu_s, nu, ray_r_mu_intersects_ground);
}

ScatteringCoordinates get_r_mu_mu_s_nu_from_scattering_texture_frag_coord(AtmosphereParameters atmosphere, float3 frag_coord) {
    let size = float4(
        float(SCATTERING_TEXTURE_NU_SIZE - 1),
        float(SCATTERING_TEXTURE_MU_S_SIZE),
        float(SCATTERING_TEXTURE_MU_SIZE),
        float(SCATTERING_TEXTURE_R_SIZE));
    let frag_coord_nu = floor(frag_coord.x / float(SCATTERING_TEXTURE_MU_S_SIZE));
    let frag_coord_mu_s = frag_coord.x - float(SCATTERING_TEXTURE_MU_S_SIZE) * floor(frag_coord.x / float(SCATTERING_TEXTURE_MU_S_SIZE));
    let uvwz = float4(frag_coord_nu, frag_coord_mu_s, frag_coord.y, frag_coord.z) / size;
    var coordinates = get_r_mu_mu_s_nu_from_scattering_texture_uvwz(atmosphere, uvwz);
    // Clamp nu to its valid range of values, given mu and mu_s.
    let mu = coordinates.mu;
    let mu_s = coordinates.mu_s;
    coordinates.nu = clamp(
        coordinates.nu,
        mu * mu_s - sqrt((1.0 - mu * mu) * (1.0 - mu_s * mu_s)),
        mu * mu_s + sqrt((1.0 - mu * mu) * (1.0 - mu_s * mu_s)));
    return coordinates;
}

RayleighMie compute_single_scattering_texture(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float3 frag_coord) {
    let c = get_r_mu_mu_s_nu_from_scattering_texture_frag_coord(atmosphere, frag_coord);
    return compute_single_scattering(atmosphere, transmittance_texture, c.r, c.mu, c.mu_s, c.nu, c.ray_r_mu_intersects_ground);
}

// The light arriving after `scattering_order` - 1 bounces (`GetScattering` with the order): single Rayleigh and
// Mie with their phases for the first order, the multiple-scattering table after it.
float3 get_scattering_of_order(AtmosphereParameters atmosphere, Texture3D<float4> single_rayleigh_scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> multiple_scattering_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground, int scattering_order) {
    if (scattering_order == 1) {
        let rayleigh = get_scattering(
            atmosphere, single_rayleigh_scattering_texture, linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground).rgb;
        let mie = get_scattering(
            atmosphere, single_mie_scattering_texture, linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground).rgb;
        return rayleigh * rayleigh_phase_function(nu) + mie * mie_phase_function(atmosphere.mie_phase_function_g, nu);
    }
    return get_scattering(
        atmosphere, multiple_scattering_texture, linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground).rgb;
}

float3 compute_scattering_density(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> single_rayleigh_scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> multiple_scattering_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, int scattering_order) {
    // Unit vectors for the zenith, the view direction omega and the sun direction omega_s, such that the cosine of
    // the view-zenith angle is mu, of the sun-zenith angle mu_s, and of the view-sun angle nu.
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

    // Nested loops for the integral over all the incident directions omega_i.
    for (var l = 0; l < sample_count; l++) {
        let theta = (float(l) + 0.5) * dtheta;
        let cos_theta = cos(theta);
        let sin_theta = sin(theta);
        let ray_r_theta_intersects_ground = ray_intersects_ground(atmosphere, r, cos_theta);

        // The distance and transmittance to the ground depend on theta only.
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

            // The radiance arriving from omega_i after n - 1 bounces: the table of the (n - 1)th order...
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
                scattering_order - 1);

            // ...and the paths whose last bounce is on the ground: transmittance to it, its albedo, its BRDF and
            // the irradiance it received after n - 2 bounces.
            let ground_normal = normalize(zenith_direction * r + omega_i * distance_to_ground);
            let ground_irradiance = get_irradiance(
                atmosphere, irradiance_texture, linear_sampler, atmosphere.bottom_radius, dot(ground_normal, omega_s));
            incident_radiance += transmittance_to_ground * ground_albedo * (1.0 / PI) * ground_irradiance;

            // Scattered from omega_i toward -omega: the incident radiance, the scattering coefficient and the phase
            // function for omega and omega_i, summed over Rayleigh and Mie.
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
    // The trapezoidal rule over intervals growing quadratically from the viewpoint (see compute_single_scattering).
    let sample_count = INTEGRATION_INTERVALS;
    let length = distance_to_nearest_atmosphere_boundary(atmosphere, r, mu, ray_r_mu_intersects_ground);
    var rayleigh_mie_sum = float3(0.0);
    var previous = float3(0.0);
    var previous_d = 0.0;
    for (var i = 0; i <= sample_count; i++) {
        let t = float(i) / float(sample_count);
        let d_i = length * t * t;
        // r, mu and mu_s at the integration point.
        let r_i = clamp_radius(atmosphere, sqrt(d_i * d_i + 2.0 * r * mu * d_i + r * r));
        let mu_i = clamp_cosine((r * mu + d_i) / r_i);
        let mu_s_i = clamp_cosine((r * mu_s + d_i * nu) / r_i);
        let rayleigh_mie_i = get_scattering(
            atmosphere, scattering_density_texture, linear_sampler, r_i, mu_i, mu_s_i, nu, ray_r_mu_intersects_ground).rgb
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
    // Approximate average of the cosine factor mu_s over the visible fraction of the sun's disc.
    float average_cosine_factor;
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
                scattering_order) * omega.z * domega;
        }
    }
    return result;
}

struct RMuS {
    float r;
    float mu_s;

};
RMuS make_RMuS(float a0, float a1) { RMuS r; r.r = a0; r.mu_s = a1; return r; }
RMuS get_r_mu_s_from_irradiance_texture_uv(AtmosphereParameters atmosphere, float2 uv) {
    let x_mu_s = get_unit_range_from_texture_coord(uv.x, IRRADIANCE_TEXTURE_WIDTH);
    let x_r = get_unit_range_from_texture_coord(uv.y, IRRADIANCE_TEXTURE_HEIGHT);
    return make_RMuS(
        atmosphere.bottom_radius + x_r * (atmosphere.top_radius - atmosphere.bottom_radius),
        clamp_cosine(2.0 * x_mu_s - 1.0));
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
        scattering_order);
}

// --- runtime.glsl ---------------------------------------------------------------------------------------------

// The scattered light along a view ray split as the game recombines it (`naval_sky::atmosphere`): single Rayleigh
// (no phase), the higher orders (divided by the Rayleigh phase, as the tables store them), single Mie (no phase),
// and the transmittance. takram's GetSkyRadiance returns (rayleigh + multiple) * RayleighPhaseFunction(nu) +
// mie * MiePhaseFunction(g, nu); [`combine`] does exactly that.

// The atmosphere's tables, precomputed on the GPU as compute passes: takram's PrecomputedTexturesGenerator
// (`packages/atmosphere/src/PrecomputedTexturesGenerator.ts` and `src/shaders/precompute/*.frag`, three-geospatial
// at b012ad06) over Bruneton's functions (`naval_sky::bruneton`), in radiance (its luminanceFromRadiance is the
// identity): transmittance; direct irradiance; single Rayleigh and Mie scattering; then for scattering orders 2, 3
// and 4 the scattering density, the indirect irradiance and the multiple scattering, accumulated into the
// scattering, higher-order and irradiance tables; and a resolve that writes the accumulated values into the tables
// the runtime samples, so a recompute swaps the sky's tables in one go. Group 0 is left empty (as the sky's other
// passes leave it); group 1 holds the parameters, group 2 what a pass reads, group 3 what it writes. The textures
// the passes both write and later sample are half floats (takram's half-float path); accumulation is float32 in
// storage buffers, and transmittance float32 throughout. See THIRD_PARTY.md for the notices.


struct Order {

    // The scattering order this pass computes (2, 3 or 4).
    int value;
    int padding_a;
    int padding_b;
    int padding_c;

};[[vk::binding(0, 1)]] ConstantBuffer<AtmosphereParameters> atmosphere;
[[vk::binding(1, 1)]] ConstantBuffer<Order> order;

[[vk::binding(0, 2)]] Texture2D<float4> transmittance_texture;
// Single Rayleigh scattering for order 2, the previous order's multiple scattering after it (takram shares one
// texture between them, as Bruneton's demo does).
[[vk::binding(1, 2)]] Texture3D<float4> rayleigh_or_multiple_texture;
[[vk::binding(2, 2)]] Texture3D<float4> single_mie_texture;
[[vk::binding(3, 2)]] Texture3D<float4> scattering_density_texture;
[[vk::binding(4, 2)]] Texture2D<float4> delta_irradiance_texture;
[[vk::binding(5, 2)]] SamplerState linear_sampler;

[[vk::binding(0, 3)]] [vk::image_format("rgba32f")] RWTexture2D<float4> transmittance_out;
[[vk::binding(1, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> delta_irradiance_out;
[[vk::binding(2, 3)]] [vk::image_format("rgba16f")] RWTexture3D<float4> rayleigh_or_multiple_out;
[[vk::binding(3, 3)]] [vk::image_format("rgba16f")] RWTexture3D<float4> single_mie_out;
[[vk::binding(4, 3)]] [vk::image_format("rgba16f")] RWTexture3D<float4> scattering_density_out;
[[vk::binding(5, 3)]] RWStructuredBuffer<float4> scattering_sum;
[[vk::binding(6, 3)]] RWStructuredBuffer<float4> higher_order_sum;
[[vk::binding(7, 3)]] RWStructuredBuffer<float4> single_mie_sum;
[[vk::binding(8, 3)]] RWStructuredBuffer<float4> irradiance_sum;
// The runtime's tables, written by the resolve.
[[vk::binding(9, 3)]] [vk::image_format("rgba16f")] RWTexture3D<float4> scattering_final;
[[vk::binding(10, 3)]] [vk::image_format("rgba16f")] RWTexture3D<float4> single_mie_final;
[[vk::binding(11, 3)]] [vk::image_format("rgba16f")] RWTexture3D<float4> higher_order_final;
[[vk::binding(12, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> irradiance_final;

static const uint SCATTERING_WIDTH = uint(SCATTERING_TEXTURE_NU_SIZE * SCATTERING_TEXTURE_MU_S_SIZE);
static const uint SCATTERING_HEIGHT = uint(SCATTERING_TEXTURE_MU_SIZE);
static const uint SCATTERING_DEPTH = uint(SCATTERING_TEXTURE_R_SIZE);

uint scattering_index(uint3 id) {
    return id.x + SCATTERING_WIDTH * (id.y + SCATTERING_HEIGHT * id.z);
}

bool outside_scattering(uint3 id) {
    return id.x >= SCATTERING_WIDTH || id.y >= SCATTERING_HEIGHT || id.z >= SCATTERING_DEPTH;
}

bool outside_irradiance(uint3 id) {
    return id.x >= uint(IRRADIANCE_TEXTURE_WIDTH) || id.y >= uint(IRRADIANCE_TEXTURE_HEIGHT);
}

uint irradiance_index(uint3 id) {
    return id.x + uint(IRRADIANCE_TEXTURE_WIDTH) * id.y;
}

// transmittance.frag
[shader("compute")]
[numthreads(8,  8, 1)]
void transmittance_main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= uint(TRANSMITTANCE_TEXTURE_WIDTH) || id.y >= uint(TRANSMITTANCE_TEXTURE_HEIGHT)) {
        return;
    }
    let optical_depth = compute_optical_depth_to_top_atmosphere_boundary_texture(atmosphere, float2(id.xy) + 0.5);
    transmittance_out[id.xy] = float4(optical_depth, 1.0);
}

// directIrradiance.frag: the direct irradiance into the delta, and the irradiance table zeroed (it holds only the
// sky's light).
[shader("compute")]
[numthreads(8,  8, 1)]
void direct_irradiance_main(uint3 id : SV_DispatchThreadID) {
    if (outside_irradiance(id)) {
        return;
    }
    let delta = compute_direct_irradiance_texture(atmosphere, transmittance_texture, float2(id.xy) + 0.5);
    delta_irradiance_out[id.xy] = float4(delta, 1.0);
    irradiance_sum[irradiance_index(id)] = float4(0.0, 0.0, 0.0, 1.0);
}

// singleScattering.frag: the deltas, the scattering table's first values (Rayleigh in rgb, Mie's red in alpha) and
// the single-Mie table.
[shader("compute")]
[numthreads(8,  8,  1)]
void single_scattering_main(uint3 id : SV_DispatchThreadID) {
    if (outside_scattering(id)) {
        return;
    }
    let single = compute_single_scattering_texture(atmosphere, transmittance_texture, float3(id) + 0.5);
    rayleigh_or_multiple_out[id] = float4(single.rayleigh, 1.0);
    single_mie_out[id] = float4(single.mie, 1.0);
    let index = scattering_index(id);
    scattering_sum[index] = float4(single.rayleigh, single.mie.r);
    single_mie_sum[index] = float4(single.mie, 1.0);
    higher_order_sum[index] = float4(0.0);
}

// scatteringDensity.frag
[shader("compute")]
[numthreads(8,  8,  1)]
void scattering_density_main(uint3 id : SV_DispatchThreadID) {
    if (outside_scattering(id)) {
        return;
    }
    let c = get_r_mu_mu_s_nu_from_scattering_texture_frag_coord(atmosphere, float3(id) + 0.5);
    let density = compute_scattering_density(
        atmosphere,
        transmittance_texture,
        rayleigh_or_multiple_texture,
        single_mie_texture,
        rayleigh_or_multiple_texture,
        delta_irradiance_texture,
        linear_sampler,
        c.r,
        c.mu,
        c.mu_s,
        c.nu,
        order.value);
    scattering_density_out[id] = float4(density, 1.0);
}

// indirectIrradiance.frag: from the previous order's scattering, into the delta and added to the table.
[shader("compute")]
[numthreads(8,  8, 1)]
void indirect_irradiance_main(uint3 id : SV_DispatchThreadID) {
    if (outside_irradiance(id)) {
        return;
    }
    let delta = compute_indirect_irradiance_texture(
        atmosphere,
        rayleigh_or_multiple_texture,
        single_mie_texture,
        rayleigh_or_multiple_texture,
        linear_sampler,
        float2(id.xy) + 0.5,
        order.value - 1);
    delta_irradiance_out[id.xy] = float4(delta, 1.0);
    let index = irradiance_index(id);
    irradiance_sum[index] = irradiance_sum[index] + float4(delta, 0.0);
}

// multipleScattering.frag: into the delta, and added (over the Rayleigh phase) to the scattering and higher-order
// tables.
[shader("compute")]
[numthreads(8,  8,  1)]
void multiple_scattering_main(uint3 id : SV_DispatchThreadID) {
    if (outside_scattering(id)) {
        return;
    }
    let c = get_r_mu_mu_s_nu_from_scattering_texture_frag_coord(atmosphere, float3(id) + 0.5);
    let delta = compute_multiple_scattering(
        atmosphere,
        transmittance_texture,
        scattering_density_texture,
        linear_sampler,
        c.r,
        c.mu,
        c.mu_s,
        c.nu,
        c.ray_r_mu_intersects_ground);
    rayleigh_or_multiple_out[id] = float4(delta, 1.0);
    let added = float4(delta / rayleigh_phase_function(c.nu), 0.0);
    let index = scattering_index(id);
    scattering_sum[index] = scattering_sum[index] + added;
    higher_order_sum[index] = higher_order_sum[index] + added;
}

// The accumulated scattering, single Mie and higher orders into the runtime's tables.
[shader("compute")]
[numthreads(8,  8,  1)]
void resolve_scattering_main(uint3 id : SV_DispatchThreadID) {
    if (outside_scattering(id)) {
        return;
    }
    let index = scattering_index(id);
    scattering_final[id] = scattering_sum[index];
    single_mie_final[id] = single_mie_sum[index];
    higher_order_final[id] = float4(higher_order_sum[index].rgb, 1.0);
}

[shader("compute")]
[numthreads(8,  8, 1)]
void resolve_irradiance_main(uint3 id : SV_DispatchThreadID) {
    if (outside_irradiance(id)) {
        return;
    }
    irradiance_final[id.xy] = float4(irradiance_sum[irradiance_index(id)].rgb, 1.0);
}
