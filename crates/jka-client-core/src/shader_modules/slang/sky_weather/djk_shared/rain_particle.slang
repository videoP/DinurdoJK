// The second half of the draw list holds sprays. At the same index in
// the particle buffer begins the persistent water-impact history.
static const uint RAIN_IMPACT_BASE = 32768u;
struct RainParticle {
    float4 position_state; // xyz position, w: 0 inactive, 1 falling, 2 impact
    float4 velocity_age;   // xyz velocity or surface normal, w visibility or age
    float4 misc;           // impact time, two random seeds, receiver kind
};
