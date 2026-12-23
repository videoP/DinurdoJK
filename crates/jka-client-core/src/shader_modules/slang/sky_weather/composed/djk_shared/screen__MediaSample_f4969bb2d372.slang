
struct MediaSample {
    float density;
    float4 weight;
    float scattering;
    float extinction;
};

float3 noise_position(float3 position) {
    let world = planet_to_world(position);
    let height = length(position) - clouds.sun.w;
    return float3(world.x - clouds.drift.x, height, world.z - clouds.drift.z);
}
