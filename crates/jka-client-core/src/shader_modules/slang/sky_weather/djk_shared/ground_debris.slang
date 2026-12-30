// Loose ground carried off by the wind. Host: jka-environment/src/weather/ground_debris.rs.
struct GroundDebrisParticle {
    float4 position_age;  // world position, seconds lived
    float4 velocity_life; // world velocity, lifetime; lifetime 0 = free slot
    uint4 look;           // GroundDebrisRoot.look, seed
};
// 48 bytes (host PARTICLE_BYTES).

// scene/ground_debris.rs `Kind`.
static const uint DEBRIS_SAND = 0u;
static const uint DEBRIS_DIRT = 1u;
static const uint DEBRIS_GRAVEL = 2u;
static const uint DEBRIS_LEAF = 3u;
