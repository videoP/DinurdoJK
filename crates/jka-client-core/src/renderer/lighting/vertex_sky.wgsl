#import naval_sky::environment::{SkyEnvironment, env_irradiance, env_radiance}
// Change-triggered vertex-lit BSP sky bake. This uses the same Blue Water
// environment/normal/exposure equation as the lightmap compositor, but never
// runs in a frame's draw shaders. GpuVertex is 15 packed f32 (60 bytes); RGB
// begins at word 10. Only the statically collected receiver indices are written.
struct SkyVertex {
    gpu_index: u32,
    packed: u32,
    reserved: vec2<u32>,
    authored_color: vec4<f32>,
    lamp_flux: vec4<f32>,
}
struct VertexRelight {
    adjust: vec4<f32>,
    curve: vec4<f32>,
    ambient: vec4<f32>,
    minlight: vec4<f32>,
    sun: vec4<f32>,
}
struct Settings {
    moon: vec4<f32>,
    flags: vec4<u32>, // x active, y moon, z strength bits; w bits 0 vanilla, 1 isolation, 2+ receiver offset
    gain: vec4<f32>, // r_skyWorldGainMode calibration (sky_gain_calibrated)
    relight: VertexRelight,
    indirect: vec4<f32>, // x: r_worldGI strength for the baked probe volume, 0 off
}
struct ProbeInfo {
    light_from_world: mat4x4<f32>,
    falloff_intensity: vec4<f32>,
    volume_enabled_pad: vec4<f32>,
}
@group(0) @binding(0) var<storage, read> receivers: array<SkyVertex>;
@group(0) @binding(1) var<storage, read_write> world_vertex_words: array<u32>;
@group(0) @binding(2) var sky_atlas: texture_2d<f32>;
@group(0) @binding(3) var sky_atlas_sampler: sampler;
@group(0) @binding(4) var<uniform> sky_environment: SkyEnvironment;
@group(0) @binding(5) var<uniform> settings: Settings;
@group(0) @binding(6) var indirect_probes: texture_3d<f32>;
@group(0) @binding(7) var indirect_sampler: sampler;
@group(0) @binding(8) var<uniform> indirect_info: ProbeInfo;

// World GI for receivers without a lightmap: the bake's ambient-cube volume
// (E / pi), sampled as model_indirect_probe_light does.
fn vertex_indirect(gpu_index: u32) -> vec3<f32> {
    if settings.indirect.x <= 0.0 || indirect_info.volume_enabled_pad.x < 0.5 { return vec3(0.0); }
    let at = gpu_index * 15u;
    let position = vec3(bitcast<f32>(world_vertex_words[at]), bitcast<f32>(world_vertex_words[at + 1u]), bitcast<f32>(world_vertex_words[at + 2u]));
    let raw = vec3(bitcast<f32>(world_vertex_words[at + 7u]), bitcast<f32>(world_vertex_words[at + 8u]), bitcast<f32>(world_vertex_words[at + 9u]));
    let probe = (indirect_info.light_from_world * vec4(position, 1.0)).xyz;
    if dot(raw, raw) < 1e-6 || any(abs(probe) > vec3(0.5)) { return vec3(0.0); }
    let n = normalize(raw);
    let atlas = vec3<f32>(textureDimensions(indirect_probes));
    let cells = atlas / vec3(1.0, 2.0, 3.0);
    let uvw = clamp((probe + 0.5) * cells, vec3(0.5), cells - 0.5) / atlas;
    let neg = select(vec3(0.0), vec3(0.5), n < vec3(0.0));
    let x = textureSampleLevel(indirect_probes, indirect_sampler, uvw + vec3(0.0, neg.x, 0.0), 0.0);
    let y = textureSampleLevel(indirect_probes, indirect_sampler, uvw + vec3(0.0, neg.y, 1.0 / 3.0), 0.0);
    let z = textureSampleLevel(indirect_probes, indirect_sampler, uvw + vec3(0.0, neg.z, 2.0 / 3.0), 0.0);
    let w = n * n;
    return max(x.rgb / max(x.a, 0.05) * w.x + y.rgb / max(y.a, 0.05) * w.y + z.rgb / max(z.a, 0.05) * w.z, vec3(0.0)) * settings.indirect.x;
}

fn sky_octahedral_decode(e: vec2<f32>) -> vec3<f32> {
    var n = vec3(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}
// Shared analytic sky gain is included in the Rust shader builder.
fn vertex_sky_gain(packed: u32, transport: vec2<f32>) -> vec3<f32> {
    if (settings.flags.x == 0u || (packed & 0x80000000u) == 0u) { return vec3(1.0); }
    let e = vec2(f32((packed >> 11u) & 1023u), f32((packed >> 21u) & 1023u)) / 1023.0 * 2.0 - 1.0;
    let n = sky_octahedral_decode(e);
    let ambient_visibility = f32(packed & 63u) / 63.0;
    if (settings.flags.w & 1u) != 0u {
        return vanilla_sky_gain(n, settings.moon.xyz, ambient_visibility,
            clamp(bitcast<f32>(settings.flags.z), 0.0, 1.0),
            (settings.flags.w & 2u) != 0u, settings.gain);
    }
    let direct_visibility = f32((packed >> 6u) & 31u) / 31.0;
    let ambient = env_irradiance(sky_atlas, sky_atlas_sampler, sky_environment, n) / 3.14159265 * ambient_visibility;
    let moon_active = settings.flags.y != 0u;
    let direction = select(sky_environment.light_direction, settings.moon.xyz, moon_active);
    let color = select(sky_environment.light_color, vec3<f32>(0.70, 0.82, 1.0), moon_active);
    let intensity = select(sky_environment.light_intensity, settings.moon.w, moon_active);
    let direct = color * intensity * max(dot(n, direction), 0.0) * direct_visibility;
    let full_gain = sky_gain_calibrated(clamp(ambient * 0.5 + direct * 0.2, vec3(select(0.03, 0.0, settings.gain.w > 0.5)), vec3(4.0)),
        vec3(1.0), select(direction.y, -1.0, moon_active), settings.gain);
    let isolation = (settings.flags.w & 2u) != 0u;
    var weight = 1.0;
    if isolation {
        let response = select(vec2(ambient_visibility, 0.0), transport, all(transport >= vec2(0.0)));
        weight = sky_transport_daylight_share(response);
    }
    return mix(vec3(1.0), full_gain,
        clamp(bitcast<f32>(settings.flags.z), 0.0, 1.0) * weight);
}
// Match cached_sky_diffuse in the lightmap compositor: upper hemisphere only.
fn vertex_cached_sky(packed: u32) -> vec3<f32> {
    let strength = bitcast<f32>(settings.flags.z);
    if strength <= 0.0 || (packed & 0x80000000u) == 0u { return vec3(0.0); }
    let e = vec2(f32((packed >> 11u) & 1023u), f32((packed >> 21u) & 1023u)) / 1023.0 * 2.0 - 1.0;
    let n = sky_octahedral_decode(e);
    let visibility = f32(packed & 63u) / 63.0;
    if visibility <= 0.0 { return vec3(0.0); }
    let t = normalize(cross(n, select(vec3(0.0,1.0,0.0), vec3(1.0,0.0,0.0), abs(n.y)>0.9)));
    let b = cross(n,t);
    var sum = vec3<f32>(0.0);
    var count = 0.0;
    for (var i=0u; i<16u; i+=1u) {
        let u = (f32(i)+0.5)/16.0;
        let phi = f32(i)*2.39996323;
        let d = sqrt(u)*(cos(phi)*t+sin(phi)*b)+sqrt(1.0-u)*n;
        if d.y > 0.0 {
            sum += max(env_radiance(sky_atlas,sky_atlas_sampler,sky_environment,d,0.0),vec3(0.0));
            count += 1.0;
        }
    }
    return sum/max(count,1.0)*visibility*strength*0.5;
}
fn vertex_indirect_tone(rgb: vec3<f32>) -> vec3<f32> {
    let lum = max(dot(rgb,vec3(0.2126,0.7152,0.0722)),0.0);
    var curve_gain = 1.0;
    if settings.relight.curve.x > 1.0001 {
        curve_gain = mix(pow(clamp(lum,0.0,1.0),settings.relight.curve.x-1.0),1.0,
            smoothstep(0.35,0.85,lum)*settings.relight.curve.y);
    }
    return max(mix(vec3(lum),rgb,settings.relight.adjust.y)*(settings.relight.adjust.x*curve_gain),vec3(0.0));
}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x + (settings.flags.w >> 2u);
    if (index >= arrayLength(&receivers)) { return; }
    let receiver = receivers[index];
    var rgb = receiver.authored_color.rgb;
    if settings.flags.x != 0u && settings.relight.ambient.w < -0.5 {
        if receiver.lamp_flux.w >= 0.0 {
            rgb = vertex_cached_sky(receiver.packed);
            if settings.relight.minlight.w > 0.5 { rgb += receiver.lamp_flux.rgb; }
        }
    } else if settings.flags.x != 0u && settings.relight.ambient.w > 0.5 && receiver.lamp_flux.w >= 0.0 {
        rgb = vertex_indirect_tone(rgb) * vertex_sky_gain(receiver.packed, bitcast<vec2<f32>>(receiver.reserved)) + vertex_cached_sky(receiver.packed) + settings.relight.ambient.rgb;
        if settings.relight.sun.w > 0.5 { rgb += settings.relight.sun.rgb * receiver.lamp_flux.w; }
        if settings.relight.minlight.w > 0.5 { rgb += receiver.lamp_flux.rgb; }
        rgb += vertex_indirect(receiver.gpu_index);
        rgb = max(rgb,settings.relight.minlight.rgb);
    } else {
        rgb *= vertex_sky_gain(receiver.packed, bitcast<vec2<f32>>(receiver.reserved));
    }
    let offset = receiver.gpu_index * 15u + 10u;
    world_vertex_words[offset] = bitcast<u32>(rgb.x);
    world_vertex_words[offset + 1u] = bitcast<u32>(rgb.y);
    world_vertex_words[offset + 2u] = bitcast<u32>(rgb.z);
}
